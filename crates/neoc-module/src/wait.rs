//! Functions that wait: the script thread that calls one is suspended until the work is done, and the script's other
//! threads go on meanwhile, as with neoc's own async functions.
//!
//! [`async_function`] makes one from a future. The future is polled on the script's thread; what
//! wakes it may be on any thread. A library that needs a runtime for its sockets and timers has to be given one by
//! the module.
//!
//! [`suspending`] is the part below it, for work that is not one future for each call.

use std::ffi::c_void;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use mlua::{
    AnyUserData, FromLua, FromLuaMulti, Function, IntoLuaMulti, LightUserData, Lua, MultiValue, UserData,
    Value,
};

/// The registry key of the function neoc makes waiting functions with: see [`neoc_abi::SUSPENDING`].
pub use neoc_abi::SUSPENDING;

/// The host's waker, held by this module.
struct Held(neoc_abi::Waker);

const TABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, release);

unsafe fn clone(data: *const ()) -> RawWaker {
    // SAFETY: `data` is a `Held` that `raw` boxed, alive while a waker has it; the host's functions take its `data`.
    unsafe {
        let held = &(*data.cast::<Held>()).0;
        raw(held)
    }
}

unsafe fn wake(data: *const ()) {
    // SAFETY: as in `clone`; waking by value uses the waker up.
    unsafe {
        wake_by_ref(data);
        release(data);
    }
}

unsafe fn wake_by_ref(data: *const ()) {
    // SAFETY: as in `clone`.
    unsafe {
        let held = &(*data.cast::<Held>()).0;
        (held.wake)(held.data);
    }
}

unsafe fn release(data: *const ()) {
    // SAFETY: the box `raw` made, which nothing uses after this, and the count it holds.
    unsafe {
        let held = Box::from_raw(data.cast_mut().cast::<Held>()).0;
        (held.drop)(held.data);
    }
}

/// A waker of this module's own for what `lent` wakes.
///
/// # Safety
///
/// `lent` is valid, as the host's functions and `data` in it are.
unsafe fn raw(lent: &neoc_abi::Waker) -> RawWaker {
    // SAFETY: as the caller promises.
    let data = unsafe { (lent.clone)(lent.data) };
    let own = neoc_abi::Waker { data, clone: lent.clone, wake: lent.wake, drop: lent.drop };
    RawWaker::new(Box::into_raw(Box::new(Held(own))).cast_const().cast(), &TABLE)
}

/// This module's waker behind one pointer, for whichever module polls with it.
struct Shared(Waker);

unsafe extern "C" fn share(data: *const c_void) -> *const c_void {
    // SAFETY: `data` is of an `Arc` that `lend` made or this counted, alive while whoever holds it calls this.
    unsafe { Arc::increment_strong_count(data.cast::<Shared>()) };
    data
}

unsafe extern "C" fn ring(data: *const c_void) {
    // SAFETY: as in `share`.
    unsafe { &*data.cast::<Shared>() }.0.wake_by_ref();
}

unsafe extern "C" fn unshare(data: *const c_void) {
    // SAFETY: the count `share` gave.
    drop(unsafe { Arc::from_raw(data.cast::<Shared>()) });
}

/// Runs `f` with the address of `waker` as a [`neoc_abi::Waker`], valid until it returns.
pub(crate) fn lend<T>(waker: &Waker, f: impl FnOnce(LightUserData) -> T) -> T {
    let shared = Arc::new(Shared(waker.clone()));
    let mut lent =
        neoc_abi::Waker { data: Arc::as_ptr(&shared).cast(), clone: share, wake: ring, drop: unshare };
    f(LightUserData((&raw mut lent).cast()))
}

/// Runs `f` with a waker of this module's own for the one at `at`.
///
/// # Safety
/// `at` is the address of a [`neoc_abi::Waker`] that is valid until this returns.
pub(crate) unsafe fn lent<T>(at: LightUserData, f: impl FnOnce(&Waker) -> T) -> T {
    // SAFETY: as the caller promises; `raw` keeps a clone.
    f(&unsafe { Waker::from_raw(raw(&*at.0.cast_const().cast::<neoc_abi::Waker>())) })
}

/// `true, values...`, or `nil, error`: neoc raises the error as this module's own functions raise theirs.
fn answer(lua: &Lua, done: mlua::Result<MultiValue>) -> mlua::Result<MultiValue> {
    match done {
        Ok(mut values) => {
            values.push_front(Value::Boolean(true));
            Ok(values)
        }
        Err(error) => (Value::Nil, error).into_lua_multi(lua),
    }
}

/// Makes a Lua function that waits. `state` is what one call keeps: `start` gives it from the call's arguments, and
/// `poll` goes on with it. `poll` returns what the call returns, or `Pending` once the waker of its context will be
/// woken, as [`Future::poll`] does. `cancel` is told when a call is let go of before it is done, unless the engine is
/// gone too: then `state` has been freed.
///
/// A future wakes only whoever polled it last. If scripts can call this twice at once for the same `state`, `start`
/// has to refuse the second, or the first is never woken; `cancel` then says that the first is gone.
///
/// # Errors
///
/// The neoc that runs this module has no [`SUSPENDING`] (it is older than this).
pub fn suspending(
    lua: &Lua,
    start: impl Fn(&Lua, MultiValue) -> mlua::Result<Value> + mlua::MaybeSend + 'static,
    poll: impl Fn(&Lua, &mut Context<'_>, Value) -> Poll<mlua::Result<MultiValue>> + mlua::MaybeSend + 'static,
    cancel: Option<Function>,
) -> mlua::Result<Function> {
    let make: Option<Function> = lua.named_registry_value(SUSPENDING)?;
    let make = make.ok_or_else(|| mlua::Error::runtime("this module needs a neoc whose modules can wait"))?;
    let poll = lua.create_function(move |lua, (waker, state): (LightUserData, Value)| {
        // SAFETY: neoc calls this with the address of a waker that is valid until it returns; `raw` keeps a clone.
        let waker = unsafe { Waker::from_raw(raw(&*waker.0.cast_const().cast::<neoc_abi::Waker>())) };
        match poll(lua, &mut Context::from_waker(&waker), state) {
            Poll::Pending => (false,).into_lua_multi(lua),
            Poll::Ready(done) => answer(lua, done),
        }
    })?;
    let start = lua.create_function(move |lua, args| {
        answer(lua, start(lua, args).map(|state| MultiValue::from_iter([state])))
    })?;
    make.call((start, poll, cancel))
}

/// What a call returned, still to be made into Lua values, which only the script's thread can do.
type Results = Box<dyn FnOnce(&Lua) -> mlua::Result<MultiValue> + Send>;
type Work = Pin<Box<dyn Future<Output = mlua::Result<Results>> + Send>>;

/// One call of an [`async_function`]: `None` once it is done, or let go of.
struct Call(Mutex<Option<Work>>);
impl UserData for Call {}
impl Call {
    fn work(&self) -> MutexGuard<'_, Option<Work>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Makes a Lua function whose work is a future. `f` is called on the script's thread and reads what it needs of Lua
/// there: the future has the arguments as Rust values, and what it gives becomes Lua values once it is done.
///
/// ```ignore
/// let get = async_function(lua, |_, url: String| Ok(async move { fetch(&url).await.map_err(mlua::Error::external) }))?;
/// ```
///
/// # Errors
///
/// As [`suspending`].
pub fn async_function<A, R, F, Fut>(lua: &Lua, f: F) -> mlua::Result<Function>
where
    A: FromLuaMulti,
    R: IntoLuaMulti + Send + 'static,
    F: Fn(&Lua, A) -> mlua::Result<Fut> + mlua::MaybeSend + 'static,
    Fut: Future<Output = mlua::Result<R>> + Send + 'static,
{
    let start = move |lua: &Lua, args: MultiValue| {
        let work = f(lua, A::from_lua_multi(args, lua)?)?;
        let work: Work = Box::pin(async move {
            let results = work.await?;
            Ok(Box::new(move |lua: &Lua| results.into_lua_multi(lua)) as Results)
        });
        lua.create_userdata(Call(Mutex::new(Some(work)))).map(Value::UserData)
    };
    let poll = |lua: &Lua, cx: &mut Context<'_>, state: Value| {
        let call = AnyUserData::from_lua(state, lua)?;
        let call = call.borrow::<Call>()?;
        let mut work = call.work();
        let Some(going) = work.as_mut() else { return Poll::Ready(Ok(MultiValue::new())) };
        let done = std::task::ready!(going.as_mut().poll(cx));
        *work = None;
        Poll::Ready(done?(lua))
    };
    let cancel = lua.create_function(|_, call: AnyUserData| {
        let work = call.borrow::<Call>()?.work().take();
        drop(work);
        Ok(())
    })?;
    suspending(lua, start, poll, Some(cancel))
}
