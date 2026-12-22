//! Functions that a library calls from its own threads: a script's function as a value of Rust that is `Send`, `Sync`
//! and `Clone`, as a closure that captured only such values is.
//!
//! [`Moved::visit`] runs it where it is called. [`Moved::call`] is a future: the function runs
//! in a coroutine, wherever the library polls it, and a call in it that waits lets that thread go on with other work
//! ([`waiting`]).
//!
//! It runs in a VM of the thread's, not in the script's, so calls run at the same time: [`neoc_abi::MOVED`] says what
//! the function takes along. What a VM has stays in it: everything here that holds a Lua value is used, and let go of,
//! only while that VM is entered.

use std::ffi::{c_int, c_void};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use mlua::{Function, LightUserData, Lua, MultiValue, Table, Thread, Value, ffi};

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

/// A coroutine, and what it waits for: `poll(state, waker)`.
struct Going {
    thread: Thread,
    poll: Function,
    state: Value,
}

/// Lua values kept between two polls.
struct Kept(Option<Going>);
// SAFETY: `Call` takes out what is in it, and uses and drops that, only in the VM the values are of, which one thread
// has at a time. What is still in it when it is dropped is left to the VM.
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
            let (thread, mut args) = match std::mem::replace(step, Step::Over) {
                Step::New(give) => {
                    let thread = lua.create_thread(named(lua, function)?)?;
                    driven(lua)?.raw_set(&thread, true)?;
                    (thread, give(lua)?)
                }
                Step::Waits(_, mut kept) => {
                    let Some(going) = kept.0.take() else { return Ok(None) };
                    if !polled(&going, cx.waker())? {
                        *step = Step::Waits(vm, Kept(Some(going)));
                        return Ok(None);
                    }
                    (going.thread, MultiValue::new())
                }
                Step::Over => return Err(mlua::Error::runtime("the call is over")),
            };
            loop {
                let mut values: MultiValue = thread.resume(std::mem::take(&mut args))?;
                if !thread.is_resumable() {
                    let take = take.take().ok_or_else(|| mlua::Error::runtime("the call is over"))?;
                    return take(lua, values).map(Some);
                }
                let waits = matches!(values.pop_front(), Some(Value::LightUserData(at)) if at.0.addr() == neoc_abi::WAITS);
                let (Some(Value::Function(poll)), Some(state), true) =
                    (values.pop_front(), values.pop_front(), waits)
                else {
                    return Err(mlua::Error::runtime(
                        "a function called by a library yielded: there is nothing here to resume it",
                    ));
                };
                let going = Going { thread: thread.clone(), poll, state };
                if !polled(&going, cx.waker())? {
                    *step = Step::Waits(vm, Kept(Some(going)));
                    return Ok(None);
                }
            }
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

/// Goes on with what the coroutine waits for. True when it is resumed.
fn polled(going: &Going, waker: &Waker) -> mlua::Result<bool> {
    crate::wait::lend(waker, |waker| going.poll.call((&going.state, waker)))
}

impl<G, T> Drop for Call<G, T> {
    fn drop(&mut self) {
        let Step::Waits(vm, kept) = &mut self.step else { return };
        let mut kept = Kept(kept.0.take());
        self.moved.later(*vm, move |lua| {
            // the whole of it goes along, which is what is `Send`
            let kept = &mut kept;
            if let Some(going) = kept.0.take() {
                // what it waited for ends now, not when it is collected
                let _ended = going.poll.call::<Value>((&going.state, Value::Nil));
                // SAFETY: the coroutine waits, so it is not running, and nothing resumes it again: its stack may be
                // emptied. The one argument is taken off this stack.
                let _closed: mlua::Result<()> = unsafe {
                    lua.exec_raw(going.thread, |state| {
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

/// The coroutines a [`Call`] resumes, as this module found them in a VM: every call asks, and a look-up by name makes a
/// string. This module's own app data: a module has an mlua to itself.
struct Driven(Table);

fn driven(lua: &Lua) -> mlua::Result<Table> {
    if let Some(driven) = lua.app_data_ref::<Driven>() {
        return Ok(driven.0.clone());
    }
    let driven: Table = lua.named_registry_value(neoc_abi::DRIVEN)?;
    lua.set_app_data(Driven(driven.clone()));
    Ok(driven)
}

/// Makes a Lua function that waits for its one argument, `state`. In a coroutine that a [`Call`] runs, the call pauses
/// until `poll` says it is ready (without a waker: it is given up); then, as anywhere else, `block` gives what it came to.
///
/// # Errors
/// Out of memory.
pub fn waiting(
    lua: &Lua,
    poll: impl Fn(&Lua, Value, Option<&Waker>) -> mlua::Result<bool> + mlua::MaybeSend + 'static,
    block: Function,
) -> mlua::Result<Function> {
    let driven: Option<Table> = lua.named_registry_value(neoc_abi::DRIVEN)?;
    let Some(driven) = driven else { return Ok(block) };
    let poll =
        lua.create_function(move |lua, (state, waker): (Value, Option<LightUserData>)| match waker {
            // SAFETY: a library's call gives the address of a waker that is valid until this returns.
            Some(waker) => unsafe { crate::wait::lent(waker, |waker| poll(lua, state, Some(waker))) },
            None => poll(lua, state, None),
        })?;
    let coroutine: Table = lua.globals().get("coroutine")?;
    let (running, pause): (Function, Function) = (coroutine.get("running")?, coroutine.get("yield")?);
    lua.load(
        "local driven, running, pause, waits, poll, block = ...
        return function(state)
            local thread = running()
            if thread and driven[thread] then pause(waits, poll, state) end
            return block(state)
        end",
    )
    .set_name("=await")
    .call((driven, running, pause, LightUserData(neoc_abi::WAITS as *mut c_void), poll, block))
}
