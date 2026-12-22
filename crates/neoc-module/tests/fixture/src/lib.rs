//! `require("hello_native")` gives `{ greet = function(name), add = function(a, b), host_array = function(t),
//! build = "a" }`: `build` is `"b"` in the `build-b` variant, so a test can tell two copies apart.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use mlua::prelude::*;

/// How many times a timer was polled, and how many were let go of before they were done.
static POLLED: AtomicUsize = AtomicUsize::new(0);
static LET_GO: AtomicUsize = AtomicUsize::new(0);

/// Done once another thread has slept: that thread wakes it `times` over, and once more long after it is done.
struct Timer {
    done: Arc<AtomicBool>,
    waker: Arc<Mutex<Option<Waker>>>,
    over: bool,
}

impl Timer {
    fn new(after: Duration, times: usize) -> Self {
        let (done, waker) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None::<Waker>)));
        let (d, w) = (done.clone(), waker.clone());
        std::thread::spawn(move || {
            std::thread::sleep(after);
            d.store(true, Ordering::Release);
            let kept = w.lock().unwrap().clone();
            for _ in 0..times {
                kept.iter().for_each(Waker::wake_by_ref);
            }
            std::thread::sleep(after);
            kept.into_iter().for_each(Waker::wake);
        });
        Self { done, waker, over: false }
    }
}

impl Future for Timer {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        POLLED.fetch_add(1, Ordering::Relaxed);
        *self.waker.lock().unwrap() = Some(cx.waker().clone());
        if self.done.load(Ordering::Acquire) {
            self.over = true;
            return Poll::Ready(());
        }
        Poll::Pending
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if !self.over {
            LET_GO.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// A timer that is a value of the script's, with a waiting method: `t:await()`, for one thread at a time.
struct Later(RefCell<Timer>, Cell<bool>);
impl LuaUserData for Later {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("await", |lua, _| {
            lua.named_registry_value::<LuaFunction>("hello_native.await")
        });
    }
}

fn waits(lua: &Lua, exports: &LuaTable) -> LuaResult<()> {
    use neoc_module::wait::{async_function, suspending};
    let ms = Duration::from_millis;
    exports.set(
        "sleep",
        async_function(lua, move |_, (n, value, times): (u64, String, Option<usize>)| {
            Ok(async move {
                Timer::new(ms(n), times.unwrap_or(1)).await;
                Ok((value, n))
            })
        })?,
    )?;
    exports.set(
        "sleep_then_fail",
        async_function(lua, move |_, n: u64| {
            Ok(async move {
                Timer::new(ms(n), 1).await;
                Err::<(), _>(LuaError::runtime("it failed later"))
            })
        })?,
    )?;
    exports.set("at_once", async_function(lua, |_, n: f64| Ok(async move { Ok(n + 1.0) }))?)?;
    let poll = |lua: &Lua, cx: &mut Context<'_>, state: LuaValue| {
        let Some(t) = state.as_userdata() else { return Poll::Ready(Err(LuaError::runtime("not a timer"))) };
        let later = t.borrow::<Later>()?;
        let mut t = later.0.borrow_mut();
        let done = Pin::new(&mut *t).poll(cx);
        later.1.set(done.is_pending());
        done.map(|()| "done".into_lua_multi(lua))
    };
    let start = |_: &Lua, args: LuaMultiValue| {
        let state = args.into_iter().next().unwrap_or(LuaValue::Nil);
        let Some(t) = state.as_userdata() else { return Err(LuaError::runtime("not a timer")) };
        if t.borrow::<Later>()?.1.replace(true) {
            return Err(LuaError::runtime("another thread waits for it"));
        }
        Ok(state)
    };
    let cancel = lua.create_function(|_, t: LuaAnyUserData| {
        t.borrow::<Later>()?.1.set(false);
        Ok(())
    })?;
    lua.set_named_registry_value("hello_native.await", suspending(lua, start, poll, Some(cancel))?)?;
    let later = move |_: &Lua, n: u64| Ok(Later(RefCell::new(Timer::new(ms(n), 1)), Cell::new(false)));
    exports.set("later", lua.create_function(later)?)?;
    exports.set(
        "counts",
        lua.create_function(|_, ()| Ok((POLLED.load(Ordering::Relaxed), LET_GO.load(Ordering::Relaxed))))?,
    )?;
    Ok(())
}

#[mlua::lua_module]
pub fn hello_native(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;
    exports.set("greet", lua.create_function(|_, name: String| Ok(format!("hello, {name}")))?)?;
    exports.set("add", lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?)?;
    exports.set("build", if cfg!(feature = "build-b") { "b" } else { "a" })?;
    // whether `t` carries the array metatable the host publishes: this module's own mlua has another one
    exports.set(
        "host_array",
        lua.create_function(|lua, t: LuaTable| {
            let host: Option<LuaTable> = lua.named_registry_value(neoc_module::ARRAY_METATABLE)?;
            Ok(host.is_some_and(|host| t.metatable() == Some(host)))
        })?,
    )?;
    waits(lua, &exports)?;
    Ok(exports)
}

// the variants built to be refused: a wrong `neoc_module_abi`, and none
#[cfg(any(feature = "stale-abi", feature = "no-abi"))]
use neoc_module as _;

#[cfg(not(any(feature = "stale-abi", feature = "no-abi")))]
neoc_module::abi!();

#[cfg(all(feature = "stale-abi", not(feature = "no-abi")))]
#[unsafe(no_mangle)]
pub extern "C" fn neoc_module_abi() -> *const std::os::raw::c_char {
    c"neoc-module/1 luau/1 mlua/0.0.0".as_ptr()
}
