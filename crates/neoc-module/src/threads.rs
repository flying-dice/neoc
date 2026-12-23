//! The host's threads, for the async runtime of a module: see [`neoc_abi::Threads`].

// a job is one word to the host
#![allow(unsafe_code)]

use std::ffi::{c_int, c_void};
use std::mem::{ManuallyDrop, MaybeUninit};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Duration;

use neoc_abi::Threads;

static HOST: AtomicPtr<Threads> = AtomicPtr::new(std::ptr::null_mut());

/// Remembers whose threads there are.
pub(crate) fn note(lua: &mlua::Lua) -> mlua::Result<()> {
    if let Some(at) = lua.named_registry_value::<Option<mlua::LightUserData>>(neoc_abi::THREADS)? {
        HOST.store(at.0.cast(), Ordering::Release);
    }
    Ok(())
}

/// The host's threads.
#[derive(Clone, Copy)]
pub struct Host(&'static Threads);

/// The host's threads, if it has any to lend: asked where a script runs.
#[must_use]
pub fn host() -> Option<Host> {
    // SAFETY: the host gives the address of something as old as the process, or none.
    let host = unsafe { HOST.load(Ordering::Acquire).as_ref() }?;
    // SAFETY: as `Threads::ready` says.
    (unsafe { (host.ready)() } != 0).then_some(Host(host))
}

/// Something one of the threads goes on with.
pub trait Job: Send + 'static {
    /// Goes on with it.
    fn run(self);
}

/// Whether a job is its own word, and nothing is allocated for it.
const fn fits<J>() -> bool {
    size_of::<J>() <= size_of::<*mut c_void>() && align_of::<J>() <= align_of::<*mut c_void>()
}

fn word<J: Job>(job: J) -> *mut c_void {
    if !fits::<J>() {
        return Box::into_raw(Box::new(job)).cast();
    }
    let mut word = MaybeUninit::<*mut c_void>::zeroed();
    // SAFETY: there is room for it, and any word is a pointer nobody follows.
    unsafe {
        word.as_mut_ptr().cast::<J>().write(job);
        word.assume_init()
    }
}

unsafe extern "C" fn run<J: Job>(job: *mut c_void) {
    // SAFETY: `job` is what `word` made of a `J`, and it is given once.
    let job = unsafe {
        if fits::<J>() { (&raw const job).cast::<J>().read() } else { *Box::from_raw(job.cast::<J>()) }
    };
    job.run();
}

unsafe extern "C" fn call<F: FnMut()>(f: *mut c_void) {
    // SAFETY: `f` is the function `Host::block` has, which waits for this.
    unsafe { (*f.cast::<F>())() }
}

unsafe extern "C" fn turn<F: FnMut() -> Option<Duration>>(f: *mut c_void) -> u64 {
    // SAFETY: `f` is what `Host::watch` gave for good, and it is not called twice at once.
    let next = unsafe { (*f.cast::<F>())() };
    next.map_or(neoc_abi::threads::NEVER, |next| u64::try_from(next.as_nanos()).unwrap_or(u64::MAX - 1))
}

impl Host {
    /// Has one of the threads run `job`: after what is ready already, if it `yields`.
    pub fn run<J: Job>(self, job: J, yields: bool) {
        // SAFETY: `run::<J>` takes what `word` makes of a `J`, on any thread since a job is `Send`.
        unsafe { (self.0.run)(word(job), run::<J>, c_int::from(yields)) }
    }

    /// Calls `f` now, on this thread, whose work the others take over.
    pub fn block<F: FnMut()>(self, f: F) {
        let mut f = ManuallyDrop::new(f);
        // SAFETY: `f` outlives the call, and is of the type that `call` is told.
        unsafe {
            (self.0.block)((&raw mut *f).cast(), call::<F>);
            ManuallyDrop::drop(&mut f);
        }
    }

    /// Calls `f` now and whenever `fd` is readable, and after what it answers, for good. `fd` is never closed. False if
    /// the host cannot.
    #[must_use]
    pub fn watch<F: FnMut() -> Option<Duration> + Send + 'static>(self, fd: c_int, f: F) -> bool {
        let f = Box::into_raw(Box::new(f));
        // SAFETY: `f` is given for good, may go to any thread, and is of the type that `turn` is told.
        let watched = unsafe { (self.0.watch)(fd, f.cast(), turn::<F>) } != 0;
        if !watched {
            // SAFETY: the host did not take it.
            drop(unsafe { Box::from_raw(f) });
        }
        watched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct Small(Arc<std::sync::atomic::AtomicUsize>);
    struct Large([u64; 4], Arc<std::sync::atomic::AtomicUsize>);
    impl Job for Small {
        fn run(self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    impl Job for Large {
        fn run(self) {
            self.1.fetch_add(usize::try_from(self.0[3]).unwrap(), Ordering::Relaxed);
        }
    }

    #[test]
    fn a_job_is_run_once_and_dropped_once_whether_or_not_it_fits_a_word() {
        assert!(fits::<Small>() && !fits::<Large>());
        let count = Arc::default();
        // SAFETY: each word is what `word` made of that type, given once.
        unsafe {
            run::<Small>(word(Small(Arc::clone(&count))));
            run::<Large>(word(Large([0, 0, 0, 7], Arc::clone(&count))));
        }
        assert_eq!((count.load(Ordering::Relaxed), Arc::strong_count(&count)), (8, 1));
    }
}
