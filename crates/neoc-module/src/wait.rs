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
use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use mlua::{
    AnyUserData, FromLua, FromLuaMulti, Function, IntoLuaMulti, LightUserData, Lua, MultiValue, Table,
    UserData, UserDataRef, Value,
};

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

/// The answer of a `poll`, or the error it raised as one.
pub(crate) fn answer_of(lua: &Lua, given: mlua::Result<MultiValue>) -> mlua::Result<MultiValue> {
    match given {
        Ok(given) => Ok(given),
        Err(error) => answer(lua, Err(error)),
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
    /// Goes on with it, as [`Future::poll`] does. What it gives is what the call returns.
    fn poll(&self, lua: &Lua, cx: &mut Context<'_>) -> Poll<mlua::Result<MultiValue>>;
    /// Whoever waited for it does not any more.
    ///
    /// # Errors
    /// Something it held could not be let go of.
    fn end(&self, lua: &Lua) -> mlua::Result<()>;
}

/// The waker, or none when it is given up; the object; and whether this is the first time.
type Asked<W> = (Option<LightUserData>, UserDataRef<W>, Option<bool>);

/// The Lua function that waits for its one argument, a `W`: made once for each type in each VM.
///
/// It is the same wherever it is called. In a coroutine that a library's call resumes ([`crate::moved`]) that call goes on
/// with the object; anywhere else neoc's scheduler does. Either way the caller's thread and VM are free meanwhile.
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
    let poll = lua.create_function(|lua, (waker, object, first): Asked<W>| {
        let Some(waker) = waker else {
            object.end(lua)?;
            return Ok(MultiValue::new());
        };
        if first == Some(true)
            && let Err(refused) = object.begin()
        {
            return answer(lua, Err(refused));
        }
        // SAFETY: whoever goes on with it gives the address of a waker that is valid until this returns.
        let polled = unsafe {
            neoc_abi::waker::lent(waker.0.cast_const().cast(), |waker| {
                object.poll(lua, &mut Context::from_waker(waker))
            })
        };
        polled_as(lua, polled)
    })?;
    let start = lua.create_function(|lua, object: AnyUserData| {
        let begun = object.borrow::<W>()?.begin();
        answer(lua, begun.map(|()| MultiValue::from_iter([Value::UserData(object)])))
    })?;
    let cancel = lua.create_function(|lua, object: UserDataRef<W>| object.end(lua))?;
    let wait: Function = made_by_host(lua)?.call((start, &poll, cancel))?;
    let driven: Option<Table> = lua.named_registry_value(neoc_abi::DRIVEN)?;
    let made = match driven {
        // no library calls functions in this neoc
        None => wait,
        Some(driven) => {
            let coroutine: Table = lua.globals().get("coroutine")?;
            let (running, pause): (Function, Function) = (coroutine.get("running")?, coroutine.get("yield")?);
            let waits = LightUserData(neoc_abi::WAITS as *mut _);
            lua.load(
                "local driven, running, pause, waits, poll, wait = ...
                local function done(ok, ...)
                    if ok then return ... end
                    error((...), 0)
                end
                return function(object)
                    if driven[running()] then return done(pause(waits, poll, object)) end
                    return wait(object)
                end",
            )
            .set_name("=await")
            .call((driven, running, pause, waits, poll, wait))?
        }
    };
    if lua.app_data_ref::<Made>().is_none() {
        lua.set_app_data(Made(HashMap::new()));
    }
    if let Some(mut all) = lua.app_data_mut::<Made>() {
        all.0.insert(TypeId::of::<W>(), made.clone());
    }
    Ok(made)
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
