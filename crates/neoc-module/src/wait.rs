//! Functions that wait: the script thread that calls one is suspended until the work is done, and the script's other
//! threads go on meanwhile, as with neoc's own async functions.
//!
//! [`async_function`] makes one from a future. The future is polled on the script's thread; what
//! wakes it may be on any thread. A library that needs a runtime for its sockets and timers has to be given one by
//! the module.
//!
//! [`suspending`] is the part below it, for work that is not one future for each call, and [`awaits`] is for an object
//! that is a future.

use std::any::TypeId;
use std::collections::HashMap;
use std::ffi::c_int;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use mlua::{
    AnyUserData, FromLua, FromLuaMulti, Function, IntoLuaMulti, LightUserData, Lua, MultiValue, UserData,
    UserDataRef, Value, ffi,
};

use mlua_ir::Out;
use neoc_abi::Drive;
/// The registry key of the function neoc makes waiting functions with: see [`neoc_abi::SUSPENDING`].
pub use neoc_abi::SUSPENDING;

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

fn polled_as(lua: &Lua, polled: Poll<mlua::Result<MultiValue>>) -> mlua::Result<MultiValue> {
    match polled {
        Poll::Pending => (false,).into_lua_multi(lua),
        Poll::Ready(done) => answer(lua, done),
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
    let make = made_by_host(lua)?;
    let poll = lua.create_function(move |lua, (waker, state): (LightUserData, Value)| {
        // SAFETY: neoc calls this with the address of a waker that is valid until it returns.
        let polled = unsafe {
            neoc_abi::waker::lent(waker.0.cast_const().cast(), |waker| {
                poll(lua, &mut Context::from_waker(waker), state)
            })
        };
        polled_as(lua, polled)
    })?;
    let start = lua.create_function(move |lua, args| {
        answer(lua, start(lua, args).map(|state| MultiValue::from_iter([state])))
    })?;
    make.call((start, poll, cancel))
}

fn made_by_host(lua: &Lua) -> mlua::Result<Function> {
    let make: Option<Function> = lua.named_registry_value(SUSPENDING)?;
    make.ok_or_else(|| mlua::Error::runtime("this module needs a neoc whose modules can wait"))
}

/// An object that a script waits for with a method: a future a script holds. See [`awaits`].
pub trait Awaited: UserData + 'static {
    /// Someone begins to wait for it. A future wakes only whoever polled it last, so a second one has to be refused.
    ///
    /// # Errors
    /// It cannot be waited for now.
    fn begin(&self) -> mlua::Result<()>;
    /// Goes on with it, as [`Future::poll`] does. Once it is done it puts what the call returns in `out`, and says how many
    /// values that is: a few.
    fn poll(&self, lua: &Lua, cx: &mut Context<'_>, out: &Out<'_>) -> Poll<mlua::Result<c_int>>;
    /// Whoever waited for it does not any more.
    ///
    /// # Errors
    /// Something it held could not be let go of.
    fn end(&self, lua: &Lua) -> mlua::Result<()>;
}

/// The Lua function that waits for its one argument, a `W`: made once for each type in each VM.
///
/// It is the same wherever it is called. In a coroutine that a library's call resumes ([`crate::moved`]) that call goes on
/// with the object ([`neoc_abi::Drive`]); anywhere else neoc's scheduler does. Either way the caller's thread and VM are
/// free meanwhile.
///
/// # Errors
///
/// As [`suspending`].
pub fn awaits<W: Awaited>(lua: &Lua) -> mlua::Result<Function> {
    struct Made(HashMap<TypeId, Function>);
    let known = lua.app_data_ref::<Made>().and_then(|made| made.0.get(&TypeId::of::<W>()).cloned());
    if let Some(known) = known {
        return Ok(known);
    }
    // SAFETY: the function is only called by neoc's scheduler, as `SUSPENDING` says.
    let poll = unsafe { lua.create_c_function(scheduled::<W>)? };
    let start = lua.create_function(|lua, object: AnyUserData| {
        let begun = object.borrow::<W>()?.begin();
        answer(lua, begun.map(|()| MultiValue::from_iter([Value::UserData(object)])))
    })?;
    let cancel = lua.create_function(|lua, object: UserDataRef<W>| object.end(lua))?;
    let scheduled: Function = made_by_host(lua)?.call((start, poll, cancel))?;
    // SAFETY: the function takes the one value on the stack as its upvalue, and is what is returned.
    let made: Function = unsafe {
        lua.exec_raw(scheduled, |state| {
            ffi::lua_pushcclosurek(state, wait::<W>, c"await".as_ptr(), 1, Some(goes_on::<W>));
        })?
    };
    if lua.app_data_ref::<Made>().is_none() {
        lua.set_app_data(Made(HashMap::new()));
    }
    if let Some(mut all) = lua.app_data_mut::<Made>() {
        all.0.insert(TypeId::of::<W>(), made.clone());
    }
    Ok(made)
}

/// What the running coroutine waits with, if whoever resumed it gave it something.
///
/// # Safety
/// `state` is the running coroutine.
unsafe fn drive<'a>(state: *mut ffi::lua_State) -> Option<&'a Drive> {
    // SAFETY: whoever sets the thread data of a coroutine has something at least a word long there, and does not look at a
    // `Drive` until the coroutine is back.
    unsafe { Drive::at(ffi::lua_getthreaddata(state)) }
}

/// `object:await()`. Its upvalue is the function that waits with neoc's scheduler.
unsafe extern "C-unwind" fn wait<W: Awaited>(state: *mut ffi::lua_State) -> c_int {
    // SAFETY: Luau called this in `state`. Nothing that has to be dropped is alive when it raises or yields.
    unsafe {
        if let Some(drive) = drive(state) {
            return step::<W>(state, drive, true);
        }
        // under the call, a nil: how `goes_on` knows that what is above it are the results
        ffi::lua_settop(state, 1);
        ffi::lua_pushnil(state);
        ffi::lua_insert(state, 1);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
        ffi::lua_insert(state, 2);
        let called = ffi::lua_callyieldable(state, 1, ffi::LUA_MULTRET);
        if called < 0 { called } else { ffi::lua_gettop(state) - 1 }
    }
}

/// The coroutine is resumed: there is more to wait for, or the scheduler's function has returned.
unsafe extern "C-unwind" fn goes_on<W: Awaited>(state: *mut ffi::lua_State, _: c_int) -> c_int {
    // SAFETY: as in `wait`.
    unsafe {
        if ffi::lua_type(state, 1) == ffi::LUA_TNIL {
            return ffi::lua_gettop(state) - 1;
        }
        match drive(state) {
            Some(drive) => step::<W>(state, drive, false),
            None => Lua::raise(state, mlua::Error::runtime(neoc_abi::NOT_YOURS)),
        }
    }
}

/// Goes on with the object at `at` on the stack, and puts what it came to on top: how many values, or none while there is
/// more to wait for. Without a waker the wait is given up. What goes wrong is told, and nothing unwinds.
///
/// # Safety
/// `state` is the running coroutine, in a function of this module's; `waker` is null or valid until this returns.
unsafe fn polled<W: Awaited>(
    state: *mut ffi::lua_State,
    at: c_int,
    waker: *const neoc_abi::Waker,
    first: bool,
) -> mlua::Result<Option<c_int>> {
    // SAFETY: as the caller promises.
    unsafe {
        let yieldable = ffi::lua_isyieldable(state) != 0;
        let lua = Lua::get_or_init_from_ptr(state);
        let polled = catch_unwind(AssertUnwindSafe(|| {
            lua.on_state(state, || {
                let object = lua.exec_raw_lua(|raw| {
                    ffi::lua_pushvalue(state, at);
                    raw.pop_value()
                });
                let Value::UserData(object) = object else {
                    return Err(mlua::Error::runtime("await is called on an object: x:await()"));
                };
                let object = object.borrow::<W>()?;
                if waker.is_null() {
                    return object.end(lua).map(|()| None);
                }
                if first {
                    if !yieldable {
                        return Err(mlua::Error::runtime(
                            "attempt to wait across a metamethod or a function that is not Luau's",
                        ));
                    }
                    object.begin()?;
                }
                let out = Out::new(lua, "await", state, lua.allocates_freely());
                let polled = neoc_abi::waker::lent(waker, |waker| {
                    object.poll(lua, &mut Context::from_waker(waker), &out)
                });
                match polled {
                    Poll::Pending => Ok(None),
                    Poll::Ready(done) => done.map(Some),
                }
            })
        }));
        polled.unwrap_or_else(|_| Err(mlua::Error::runtime("what is waited for panicked")))
    }
}

/// `poll(waker, object)` for neoc's scheduler: `true` and what it came to, `false`, or `nil` and an error.
unsafe extern "C-unwind" fn scheduled<W: Awaited>(state: *mut ffi::lua_State) -> c_int {
    // SAFETY: the scheduler gives the address of a waker that is valid until this returns.
    unsafe {
        let waker = ffi::lua_tolightuserdata(state, 1).cast_const().cast();
        ffi::lua_settop(state, 2);
        ffi::lua_pushboolean(state, 1);
        match polled::<W>(state, 2, waker, false) {
            Ok(Some(count)) => count + 1,
            Ok(None) => {
                ffi::lua_pushboolean(state, 0);
                1
            }
            Err(error) => {
                ffi::lua_pushnil(state);
                let lua = Lua::get_or_init_from_ptr(state);
                let error = Value::Error(Box::new(error));
                match lua.on_state(state, || lua.exec_raw_lua(|raw| raw.push_value(&error))) {
                    Ok(()) => 2,
                    Err(_) => 0,
                }
            }
        }
    }
}

/// Goes on with the object at the bottom of the stack, and returns what it came to or yields.
///
/// # Safety
/// `state` is the running coroutine, in a function of this module's.
unsafe fn step<W: Awaited>(state: *mut ffi::lua_State, drive: &Drive, first: bool) -> c_int {
    // SAFETY: as the caller promises; the waker is valid until the coroutine is back.
    unsafe {
        let polled = polled::<W>(state, 1, drive.waker, first);
        if drive.waker.is_null() {
            // the script is told once, and then stops where it waits again: what it does at the end cannot go on for ever
            if drive.waits.replace(true) {
                return ffi::lua_yield(state, 0);
            }
            drop(polled);
            return Lua::raise(state, mlua::Error::runtime(neoc_abi::GIVEN_UP));
        }
        match polled {
            Ok(Some(count)) => count,
            Ok(None) => {
                drive.waits.set(true);
                ffi::lua_yield(state, 0)
            }
            Err(error) => Lua::raise(state, error),
        }
    }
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
    // the call itself asks once: most of what is ready at once never has to be suspended. Nobody is woken for that; what is
    // not ready is asked again, with the waker that counts, as soon as the call is suspended.
    let begin = lua.create_function(move |lua, args: MultiValue| {
        let work = f(lua, A::from_lua_multi(args, lua)?)?;
        let mut work = Box::pin(work);
        match work.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())) {
            Poll::Ready(done) => done?.into_lua_multi(lua),
            Poll::Pending => {
                let work: Work = Box::pin(async move {
                    let results = work.await?;
                    Ok(Box::new(move |lua: &Lua| results.into_lua_multi(lua)) as Results)
                });
                let call = lua.create_userdata(Call(Mutex::new(Some(work))))?;
                (LightUserData(NOT_YET.as_ptr().cast_mut().cast()), call).into_lua_multi(lua)
            }
        }
    })?;
    let start = |_: &Lua, mut args: MultiValue| Ok(args.pop_front().unwrap_or(Value::Nil));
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
    let suspended = suspending(lua, start, poll, Some(cancel))?;
    // SAFETY: the two values on the stack become its upvalues, and it is what is returned.
    unsafe {
        lua.exec_raw((begin, suspended), |state| {
            ffi::lua_pushcclosurek(state, at_once, c"async".as_ptr(), 2, Some(after));
        })
    }
}

/// Its address says that a call is to be suspended.
static NOT_YET: [u8; 1] = [0];

/// Calls `begin`, and if that is not done the function that waits, which are its upvalues.
unsafe extern "C-unwind" fn at_once(state: *mut ffi::lua_State) -> c_int {
    // SAFETY: Luau called this in `state`. Nothing here has to be dropped when it raises or yields.
    unsafe {
        let args = ffi::lua_gettop(state);
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(1));
        ffi::lua_insert(state, 1);
        ffi::lua_call(state, args, ffi::LUA_MULTRET);
        if ffi::lua_gettop(state) != 2 || ffi::lua_tolightuserdata(state, 1).cast_const() != NOT_YET.as_ptr().cast() {
            return ffi::lua_gettop(state);
        }
        // the mark stays below what the call returns
        ffi::lua_pushvalue(state, ffi::lua_upvalueindex(2));
        ffi::lua_insert(state, 2);
        let called = ffi::lua_callyieldable(state, 1, ffi::LUA_MULTRET);
        if called < 0 { called } else { ffi::lua_gettop(state) - 1 }
    }
}

unsafe extern "C-unwind" fn after(state: *mut ffi::lua_State, _: c_int) -> c_int {
    // SAFETY: as in `at_once`: the mark, then the results.
    unsafe { ffi::lua_gettop(state) - 1 }
}
