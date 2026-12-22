//! What a native module uses to suspend the calling script thread: `suspending(start, poll, cancel?)`, published under
//! [`neoc_abi::SUSPENDING`]. A module links its own mlua without its `async` feature, so its functions are plain; the
//! function this makes is one of the host's ([`lifecycle::async_function`]), so the scheduler treats a wait in a module
//! as it does any other. The module's part is `neoc_module::wait`.
// a `std::task::Waker` crosses to the module as a C struct
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::task::{Poll, Waker};

use mlua::{Function, LightUserData, Lua, MultiValue, Value, WeakLua};

use crate::lifecycle::{self, Role};

/// The host's waker behind one pointer, which is what crosses.
struct Shared(Waker);

unsafe extern "C" fn clone(data: *const c_void) -> *const c_void {
    // SAFETY: `data` is from `Arc::into_raw` in `lend` or here, and is alive while whoever holds it calls this.
    unsafe { Arc::increment_strong_count(data.cast::<Shared>()) };
    data
}

unsafe extern "C" fn wake(data: *const c_void) {
    // SAFETY: as in `clone`; the count is not changed.
    let shared = unsafe { ManuallyDrop::new(Arc::from_raw(data.cast::<Shared>())) };
    shared.0.wake_by_ref();
}

unsafe extern "C" fn release(data: *const c_void) {
    // SAFETY: the one count `clone` gave is given back.
    drop(unsafe { Arc::from_raw(data.cast::<Shared>()) });
}

/// Runs `f` with the address of a waker that is valid until it returns.
fn lend<T>(shared: &Arc<Shared>, f: impl FnOnce(LightUserData) -> T) -> T {
    let mut waker = neoc_abi::Waker { data: Arc::as_ptr(shared).cast(), clone, wake, drop: release };
    f(LightUserData((&raw mut waker).cast()))
}

/// One call under way, whose module is told when it is let go of early.
struct Going {
    lua: WeakLua,
    state: Value,
    cancel: Option<Function>,
}

impl Drop for Going {
    fn drop(&mut self) {
        // once the engine is gone so is `state`, which let go of what it held as it was freed
        if let Some(cancel) = self.cancel.take()
            && self.lua.try_upgrade().is_some()
        {
            // there is no one left to give an error to: the thread that waited is gone
            if let Err(error) = cancel.call::<()>(&self.state) {
                tracing::warn!(error = %error, "a native module could not stop what a script no longer waits for");
            }
        }
    }
}

/// What a module's `start` or `poll` returned.
enum Answer {
    /// `true, values...`
    Done(MultiValue),
    /// `nil, error`, as `false, error`: what [`crate::lute::raise`] raises.
    Failed(MultiValue),
    /// `false`
    Pending,
}

fn answered(mut values: MultiValue) -> Answer {
    match values.pop_front() {
        Some(Value::Boolean(true)) => Answer::Done(values),
        Some(Value::Boolean(false)) => Answer::Pending,
        _ => {
            values.push_front(Value::Boolean(false));
            Answer::Failed(values)
        }
    }
}

fn suspending(
    lua: &Lua,
    (start, poll, cancel): (Function, Function, Option<Function>),
) -> mlua::Result<Function> {
    let native = lifecycle::async_function(lua, Role::Mixed, move |lua, args: MultiValue| {
        let (poll, cancel) = (poll.clone(), cancel.clone());
        let state = start.call::<MultiValue>(args).map(answered);
        async move {
            let state = match state? {
                Answer::Done(mut state) => state.pop_front().unwrap_or(Value::Nil),
                Answer::Failed(raised) => return Ok(raised),
                Answer::Pending => {
                    return Err(mlua::Error::runtime("a call of a native module did not start"));
                }
            };
            let mut going = Going { lua: lua.weak(), state, cancel };
            let mut shared: Option<Arc<Shared>> = None;
            std::future::poll_fn(move |cx| {
                if !shared.as_ref().is_some_and(|s| s.0.will_wake(cx.waker())) {
                    shared = Some(Arc::new(Shared(cx.waker().clone())));
                }
                let Some(shared) = &shared else { return Poll::Pending };
                let answer = lend(shared, |waker| poll.call::<MultiValue>((waker, &going.state)));
                let done = match answer.map(answered) {
                    Ok(Answer::Pending) => return Poll::Pending,
                    Ok(Answer::Done(mut results)) => {
                        results.push_front(Value::Boolean(true));
                        Ok(results)
                    }
                    Ok(Answer::Failed(raised)) => Ok(raised),
                    Err(error) => Err(error),
                };
                going.cancel = None;
                Poll::Ready(done)
            })
            .await
        }
    })?;
    // the module's error is a value of its own mlua, which this one would turn into text: raised as it is
    crate::lute::raise(lua)?.call(native)
}

/// Publishes [`suspending`] to the native modules of this engine.
pub(crate) fn publish(lua: &Lua) -> mlua::Result<()> {
    lua.set_named_registry_value(neoc_abi::SUSPENDING, lua.create_function(suspending)?)
}
