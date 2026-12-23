//! A waker that crosses between a module and its host, which may be built by two Rust compilers.
// its functions are called through a C struct
#![allow(unsafe_code)]

use core::ffi::c_void;
use std::mem::ManuallyDrop;
use std::task::{RawWaker, RawWakerVTable};

/// What a waker is to whoever made it: two words of its own.
pub type Data = [*const c_void; 2];

/// A [`std::task::Waker`] in a layout C fixes, since a module may be built by another Rust compiler than its host.
/// Each function may be called from any thread. `data` belongs to whoever made it, and none of them unwinds.
#[repr(C)]
pub struct Waker {
    /// What the functions are given the address of. It may be moved.
    pub data: Data,
    /// Makes the `data` of another waker for the same wait at `to`, which has to be dropped in turn.
    pub clone: unsafe extern "C" fn(data: *const Data, to: *mut Data),
    /// Has the wait asked again. Waking one that is over, or more than once, does nothing.
    pub wake: unsafe extern "C" fn(*const Data),
    /// Lets go of a `data` that `clone` made.
    pub drop: unsafe extern "C" fn(*mut Data),
}

// here `data` is a `std::task::Waker` itself
const _: () = assert!(
    size_of::<std::task::Waker>() == size_of::<Data>()
        && align_of::<std::task::Waker>() <= align_of::<Data>()
);

unsafe extern "C" fn clone(data: *const Data, to: *mut Data) {
    // SAFETY: `data` is a `std::task::Waker`, the one lent or one cloned here, valid while whoever has it calls this; and
    // there is room for one at `to`.
    unsafe { to.cast::<std::task::Waker>().write((*data.cast::<std::task::Waker>()).clone()) }
}

unsafe extern "C" fn wake(data: *const Data) {
    // SAFETY: as in `clone`.
    unsafe { &*data.cast::<std::task::Waker>() }.wake_by_ref();
}

unsafe extern "C" fn release(data: *mut Data) {
    // SAFETY: what `clone` made, once.
    unsafe { data.cast::<std::task::Waker>().drop_in_place() }
}

/// Runs `f` with the address of a [`Waker`] for `waker`, valid until it returns.
pub fn lend<T>(waker: &std::task::Waker, f: impl FnOnce(*const Waker) -> T) -> T {
    // SAFETY: it has the size of a `Data`, and what is read is only lent: nothing drops it.
    let data = unsafe { std::ptr::from_ref(waker).cast::<Data>().read() };
    let lent = Waker { data, clone, wake, drop: release };
    f(&raw const lent)
}

const TABLE: RawWakerVTable = RawWakerVTable::new(held_clone, held_wake, held_wake_by_ref, held_drop);

unsafe fn held_clone(held: *const ()) -> RawWaker {
    // SAFETY: `held` is a `Waker` that is valid while a `std::task::Waker` has it, as its functions and data are.
    let own = unsafe {
        let held = &*held.cast::<Waker>();
        let mut data: Data = [std::ptr::null(); 2];
        (held.clone)(&raw const held.data, &raw mut data);
        Waker { data, clone: held.clone, wake: held.wake, drop: held.drop }
    };
    RawWaker::new(Box::into_raw(Box::new(own)).cast_const().cast(), &TABLE)
}

unsafe fn held_wake(held: *const ()) {
    // SAFETY: as in `held_clone`; waking by value uses it up.
    unsafe {
        held_wake_by_ref(held);
        held_drop(held);
    }
}

unsafe fn held_wake_by_ref(held: *const ()) {
    // SAFETY: as in `held_clone`.
    unsafe {
        let held = &*held.cast::<Waker>();
        (held.wake)(&raw const held.data);
    }
}

unsafe fn held_drop(held: *const ()) {
    // SAFETY: the box `held_clone` made, once, and the data in it: `lent` never drops the one it was given.
    unsafe {
        let mut held = Box::from_raw(held.cast_mut().cast::<Waker>());
        (held.drop)(&raw mut held.data);
    }
}

/// Runs `f` with a waker of this side's for the one at `at`. What is kept is a clone.
///
/// # Safety
/// `at` is the address of a [`Waker`] that is valid until this returns.
pub unsafe fn lent<T>(at: *const Waker, f: impl FnOnce(&std::task::Waker) -> T) -> T {
    // SAFETY: as the caller promises; never dropped, for it is not this side's.
    let waker = ManuallyDrop::new(unsafe { std::task::Waker::from_raw(RawWaker::new(at.cast(), &TABLE)) });
    f(&waker)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Count(AtomicUsize);
    impl std::task::Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_waker_crosses_and_what_is_kept_outlives_the_loan() {
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = std::task::Waker::from(count.clone());
        // SAFETY: `lend`'s address is valid until its closure returns.
        let kept = super::lend(&waker, |at| unsafe {
            super::lent(at, |waker| {
                waker.wake_by_ref();
                waker.clone()
            })
        });
        drop(waker);
        assert_eq!(count.0.load(Ordering::SeqCst), 1);
        std::thread::spawn(move || {
            let again = kept.clone();
            again.wake();
            kept.wake();
        })
        .join()
        .unwrap();
        assert_eq!(count.0.load(Ordering::SeqCst), 3);
        assert_eq!(Arc::strong_count(&count), 1);
    }
}
