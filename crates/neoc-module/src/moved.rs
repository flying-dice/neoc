//! Functions that a library calls from its own threads: a script's function as a value of Rust that is `Send`, `Sync`
//! and `Clone`, as a closure that captured only such values is.
//!
//! [`Moved::visit`] runs it where it is called. [`Moved::call`] is a future: the function runs
//! in a coroutine, wherever the library polls it, and a call in it that waits lets that thread go on with other work
//! ([`crate::wait`]).
//!
//! It runs in a VM of the thread's, not in the script's, so calls run at the same time: [`neoc_abi::MOVED`] says what
//! the function takes along. What a VM has stays in it: everything here that holds a Lua value is used, and let go of,
//! only while that VM is entered.

use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use mlua::{Function, LightUserData, Lua, MultiValue, Thread, Value, ffi};

/// A script's function that any thread may call.
pub struct Moved(neoc_abi::Moved);
// SAFETY: every function in it may be called from any thread, and `data` counts its owners: `neoc_abi::Moved`.
unsafe impl Send for Moved {}
// SAFETY: as above.
unsafe impl Sync for Moved {}

impl Clone for Moved {
    fn clone(&self) -> Self {
        // SAFETY: `data` is alive while this owner is.
        Self(neoc_abi::Moved { data: unsafe { (self.0.clone)(self.0.data) }, ..self.0 })
    }
}

impl Drop for Moved {
    fn drop(&mut self) {
        // SAFETY: this owner's `data`, once.
        unsafe { (self.0.drop)(self.0.data) }
    }
}

/// What is run in a VM, then what it gave, or why the VM could not be entered.
struct Visit<F, R> {
    run: Option<F>,
    gave: Option<std::thread::Result<R>>,
    why: Option<String>,
}

unsafe extern "C" fn body<F: FnOnce(&Lua, c_int, usize) -> R, R>(
    arg: *mut c_void,
    state: *mut c_void,
    function: c_int,
    vm: usize,
) {
    // SAFETY: `enter` gives its own `Visit`, which nothing else uses until it returns.
    let visit = unsafe { &mut *arg.cast::<Visit<F, R>>() };
    let Some(run) = visit.run.take() else { return };
    visit.gave = Some(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: the host gives the running state of the VM, which is this thread's until this returns.
        run(unsafe { Lua::get_or_init_from_ptr(state.cast()) }, function, vm)
    })));
}

unsafe extern "C" fn told<F, R>(arg: *mut c_void, text: *const u8, len: usize) {
    // SAFETY: as in `body`; the text is valid until this returns.
    let (visit, text) = unsafe { (&mut *arg.cast::<Visit<F, R>>(), std::slice::from_raw_parts(text, len)) };
    visit.why = Some(String::from_utf8_lossy(text).into_owned());
}

impl Moved {
    /// Moves `function`.
    ///
    /// # Errors
    /// It captured something that threads cannot share, which the error names; or this neoc cannot move functions.
    pub fn new(lua: &Lua, function: &Function) -> mlua::Result<Self> {
        let make: Option<Function> = lua.named_registry_value(neoc_abi::MOVED)?;
        let make = make.ok_or_else(|| {
            mlua::Error::runtime("this module needs a neoc that can run a function on other threads")
        })?;
        let (at, _kept) = make.call::<(LightUserData, Value)>(function)?;
        // SAFETY: the host gives the address of one, valid while `_kept` is.
        Ok(Self(unsafe { *at.0.cast_const().cast::<neoc_abi::Moved>() }))
    }

    /// None if another thread is in `vm`.
    fn enter<R>(&self, vm: usize, run: impl FnOnce(&Lua, c_int, usize) -> R) -> mlua::Result<Option<R>> {
        fn go<F: FnOnce(&Lua, c_int, usize) -> R, R>(
            moved: &neoc_abi::Moved,
            vm: usize,
            run: F,
        ) -> mlua::Result<Option<R>> {
            let mut visit = Visit { run: Some(run), gave: None, why: None };
            // SAFETY: the visit outlives the call, and `body` and `told` are the ones for its type.
            let how =
                unsafe { (moved.enter)(moved.data, vm, body::<F, R>, told::<F, R>, (&raw mut visit).cast()) };
            match visit.gave {
                _ if how == neoc_abi::TAKEN => Ok(None),
                Some(Ok(gave)) => Ok(Some(gave)),
                Some(Err(panic)) => std::panic::resume_unwind(panic),
                None => Err(mlua::Error::runtime(
                    visit.why.unwrap_or_else(|| "the function could not be called".to_owned()),
                )),
            }
        }
        go(&self.0, vm, run)
    }

    /// Runs `run` with the function, in this thread's VM. A call in it that waits holds this thread.
    ///
    /// # Errors
    /// `run` gave one, or the VM cannot be entered.
    pub fn visit<R>(&self, run: impl FnOnce(&Lua, Function) -> mlua::Result<R>) -> mlua::Result<R> {
        let ran = self.enter(neoc_abi::ANY, |lua, function, _| run(lua, named(lua, function)?))?;
        ran.unwrap_or_else(|| Err(mlua::Error::runtime("no VM is free")))
    }

    /// Runs `run` in that VM once nobody is in it, here or on the thread that is.
    fn later<F: FnOnce(&Lua) + Send>(&self, vm: usize, run: F) {
        unsafe extern "C" fn once<F: FnOnce(&Lua)>(arg: *mut c_void, state: *mut c_void, _: c_int, _: usize) {
            // SAFETY: the box made below, once; the state is the VM's running one, this thread's until this returns.
            let (run, lua) =
                unsafe { (Box::from_raw(arg.cast::<F>()), Lua::get_or_init_from_ptr(state.cast())) };
            // nobody is left to tell, and a panic's message has been printed
            let _done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(lua)));
        }
        // SAFETY: `once` is the one for the type of the box, which is its own from here on.
        unsafe { (self.0.later)(self.0.data, vm, once::<F>, Box::into_raw(Box::new(run)).cast()) }
    }

    /// Calls it, as a future. Nothing runs until it is polled.
    pub fn call<G, T, R>(&self, give: G, take: T) -> Call<G, T>
    where
        G: FnOnce(&Lua) -> mlua::Result<MultiValue>,
        T: FnOnce(&Lua, MultiValue) -> mlua::Result<R>,
    {
        Call { moved: self.clone(), step: Step::New(give), take: Some(take) }
    }
}

/// The function the host keeps under `reference`.
fn named(lua: &Lua, reference: c_int) -> mlua::Result<Function> {
    // SAFETY: pushes one value, which is what is returned.
    unsafe {
        lua.exec_raw((), |state| {
            ffi::lua_rawgeti(state, ffi::LUA_REGISTRYINDEX, reference.into());
        })
    }
}

enum Step<G> {
    New(G),
    /// In this VM, waiting.
    Waits(usize, Kept),
    Over,
}

/// A coroutine that waits, kept between two polls.
struct Kept(Option<Thread>);
// SAFETY: `Call` takes out what is in it, and uses and drops that, only in the VM the coroutine is of, which one thread has
// at a time. What is still in it when it is dropped is left to the VM.
unsafe impl Send for Kept {}

impl Drop for Kept {
    fn drop(&mut self) {
        std::mem::forget(self.0.take());
    }
}

/// One call of a [`Moved`].
pub struct Call<G, T> {
    moved: Moved,
    step: Step<G>,
    take: Option<T>,
}

// what it is polled with is moved out of it, never pinned
impl<G, T> Unpin for Call<G, T> {}

impl<G, T, R> Future for Call<G, T>
where
    G: FnOnce(&Lua) -> mlua::Result<MultiValue>,
    T: FnOnce(&Lua, MultiValue) -> mlua::Result<R>,
{
    type Output = mlua::Result<R>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        let vm = if let Step::Waits(vm, _) = &this.step { *vm } else { neoc_abi::ANY };
        let (step, take) = (&mut this.step, &mut this.take);
        let entered = this.moved.enter(vm, |lua, function, vm| -> mlua::Result<Option<R>> {
            let (thread, args) = match std::mem::replace(step, Step::Over) {
                Step::New(give) => (lua.create_thread(named(lua, function)?)?, give(lua)?),
                Step::Waits(_, mut kept) => {
                    let Some(thread) = kept.0.take() else { return Ok(None) };
                    (thread, MultiValue::new())
                }
                Step::Over => return Err(mlua::Error::runtime("the call is over")),
            };
            let (values, waits) = resume(&thread, args, Some(cx.waker()))?;
            if thread.is_resumable() {
                if !waits {
                    return Err(mlua::Error::runtime(
                        "a function called by a library yielded: there is nothing here to resume it",
                    ));
                }
                *step = Step::Waits(vm, Kept(Some(thread)));
                return Ok(None);
            }
            let take = take.take().ok_or_else(|| mlua::Error::runtime("the call is over"))?;
            take(lua, values).map(Some)
        });
        match entered {
            Ok(Some(Ok(Some(gave)))) => Poll::Ready(Ok(gave)),
            Ok(Some(Ok(None))) => Poll::Pending,
            Ok(Some(Err(error))) | Err(error) => Poll::Ready(Err(error)),
            // this thread goes on with other work until that VM is free
            Ok(None) => {
                let waker = cx.waker().clone();
                this.moved.later(vm, move |_| waker.wake());
                Poll::Pending
            }
        }
    }
}

/// Resumes a coroutine: what it gave, and whether it waits. What it waits for is asked with `waker`, or given up.
fn resume(thread: &Thread, args: MultiValue, waker: Option<&Waker>) -> mlua::Result<(MultiValue, bool)> {
    /// The coroutine is back, however that came about.
    struct Back(*mut ffi::lua_State);
    impl Drop for Back {
        fn drop(&mut self) {
            // SAFETY: the coroutine is alive while `resume` has it.
            unsafe { ffi::lua_setthreaddata(self.0, std::ptr::null_mut()) }
        }
    }
    let go = |waker| {
        let drive = neoc_abi::Drive { mark: neoc_abi::MARK, waker, waits: Cell::new(false) };
        let state = thread.state();
        // SAFETY: `drive` outlives the time the coroutine runs, and is only looked at again after that.
        unsafe { ffi::lua_setthreaddata(state, (&raw const drive).cast_mut().cast()) };
        let back = Back(state);
        let values = thread.resume(args);
        drop(back);
        Ok((values?, drive.waits.get()))
    };
    match waker {
        Some(waker) => neoc_abi::waker::lend(waker, go),
        None => go(std::ptr::null()),
    }
}

impl<G, T> Drop for Call<G, T> {
    fn drop(&mut self) {
        let Step::Waits(vm, kept) = &mut self.step else { return };
        let mut kept = Kept(kept.0.take());
        self.moved.later(*vm, move |lua| {
            // the whole of it goes along, which is what is `Send`
            let kept = &mut kept;
            if let Some(thread) = kept.0.take() {
                // what it waited for ends now, not when it is collected; and the script puts in order what it has open
                let _ended = resume(&thread, MultiValue::new(), None);
                // SAFETY: the coroutine waits, so it is not running, and nothing resumes it again: its stack may be
                // emptied. The one argument is taken off this stack.
                let _closed: mlua::Result<()> = unsafe {
                    lua.exec_raw(thread, |state| {
                        ffi::lua_resetthread(ffi::lua_tothread(state, -1));
                        ffi::lua_pop(state, 1);
                    })
                };
            }
        });
    }
}

/// What an object's `__share` method does ([`neoc_abi::SHARE`]): `make` makes an object for the same value in a VM.
///
/// # Errors
/// This neoc cannot move functions, so nothing asks for objects.
pub fn share(
    lua: &Lua,
    make: impl Fn(&Lua) -> mlua::Result<Value> + Send + Sync + 'static,
) -> mlua::Result<()> {
    type Make = Box<dyn Fn(&Lua) -> mlua::Result<Value> + Send + Sync>;
    unsafe extern "C" fn drop_it(data: *const c_void) {
        // SAFETY: the box made below, once.
        drop(unsafe { Box::from_raw(data.cast_mut().cast::<Make>()) });
    }
    unsafe extern "C-unwind" fn open(state: *mut c_void, data: *const c_void) {
        // SAFETY: the box made below, alive until `drop_it`; the state is the VM's running one, as for any function of
        // this module, which is how it is called: it leaves its one result on the stack, or raises.
        unsafe { Lua::entrypoint1(state.cast(), |lua: &Lua| (*data.cast::<Make>())(lua)) };
    }
    let take: Option<Function> = lua.named_registry_value(neoc_abi::SHARED)?;
    let take = take.ok_or_else(|| mlua::Error::runtime("this neoc has one VM for a script"))?;
    let data = Box::into_raw(Box::new(Box::new(make) as Make)).cast_const().cast();
    let mut shared = neoc_abi::Shared { data, drop: drop_it, open };
    // read out before it returns; it fails only when there is no memory for the call
    take.call(LightUserData((&raw mut shared).cast()))
}
