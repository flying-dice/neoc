//! What a native module uses to suspend the calling script thread: `suspending(start, poll, cancel?)`, published under
//! [`neoc_abi::SUSPENDING`]. A module links its own mlua without its `async` feature, so its functions are plain; the
//! function this makes is one of the host's ([`lifecycle::async_function`]), so the scheduler treats a wait in a module
//! as it does any other. The module's part is `neoc_module::wait`.
// a `std::task::Waker` crosses to the module as a C struct
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Poll, Waker};

use mlua::{Function, LightUserData, Lua, MultiValue, Value};
use parking_lot::Mutex;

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

/// The calls of one engine that were let go of before they were done, whose modules are still to be told. A call can be
/// dropped by Luau's collector, inside which nothing may enter the VM (mlua panics, and a panic there aborts the
/// process), so a dropped call is only noted here, and [`settle`] tells its module.
#[derive(Clone, Default)]
struct LetGo(Arc<Noted>);

#[derive(Default)]
struct Noted {
    /// Whether `calls` has any: looked at on every step of the scheduler, so without its lock.
    any: AtomicBool,
    calls: Mutex<Vec<(Function, Value)>>,
}

/// One call under way, whose module is told when it is let go of early.
struct Going {
    let_go: LetGo,
    state: Value,
    cancel: Option<Function>,
}

impl Drop for Going {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let state = std::mem::replace(&mut self.state, Value::Nil);
            self.let_go.0.calls.lock().push((cancel, state));
            self.let_go.0.any.store(true, Ordering::Release);
        }
    }
}

/// Tells the modules of `lua` which of their calls were let go of: as soon as the scheduler lets go of one, at each of
/// its steps, and before a module's next call starts. Not to be called from a destructor.
pub(crate) fn settle(lua: &Lua) {
    let Some(let_go) = lua.try_app_data_ref::<LetGo>().ok().flatten().map(|let_go| let_go.clone()) else {
        return;
    };
    // a `cancel` may let go of more, or have the collector do so
    while let_go.0.any.swap(false, Ordering::AcqRel) {
        let calls = std::mem::take(&mut *let_go.0.calls.lock());
        for (cancel, state) in calls {
            // there is no one left to give an error to: the thread that waited is gone
            if let Err(error) = cancel.call::<()>(state) {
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
    let let_go = lua.app_data_ref::<LetGo>().map_or_else(LetGo::default, |let_go| let_go.clone());
    let native = lifecycle::async_function(lua, Role::Mixed, move |lua, args: MultiValue| {
        // a value whose last wait was collected can be waited for again
        settle(&lua);
        let (poll, cancel, let_go) = (poll.clone(), cancel.clone(), let_go.clone());
        let state = start.call::<MultiValue>(args).map(answered);
        async move {
            let state = match state? {
                Answer::Done(mut state) => state.pop_front().unwrap_or(Value::Nil),
                Answer::Failed(raised) => return Ok(raised),
                Answer::Pending => {
                    return Err(mlua::Error::runtime("a call of a native module did not start"));
                }
            };
            let mut going = Going { let_go, state, cancel };
            let mut shared: Option<Arc<Shared>> = None;
            std::future::poll_fn(move |cx| {
                let shared = match &mut shared {
                    Some(shared) if shared.0.will_wake(cx.waker()) => shared,
                    slot => slot.insert(Arc::new(Shared(cx.waker().clone()))),
                };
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
    lua.set_app_data(LetGo::default());
    lua.set_named_registry_value(neoc_abi::SUSPENDING, lua.create_function(suspending)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::task::Context;

    /// A module's function whose work never ends; its `cancel` counts in the global `cancelled`.
    fn never(lua: &Lua) -> Function {
        let suspending: Function = lua.named_registry_value(neoc_abi::SUSPENDING).unwrap();
        lua.load(
            r"
            local suspending = ...
            cancelled = 0
            return suspending(function() return true, {} end, function() return false end,
                function() cancelled += 1 end)
            ",
        )
        .call(suspending)
        .unwrap()
    }

    fn poll_once_and_drop(call: impl Future) {
        let mut call = Box::pin(call);
        let waker = futures::task::noop_waker();
        assert!(call.as_mut().poll(&mut Context::from_waker(&waker)).is_pending());
    }

    fn cancelled(lua: &Lua) -> i64 {
        lua.globals().get("cancelled").unwrap()
    }

    /// The collector drops the call of a thread nobody holds, where the VM may not be entered: calling `cancel` there
    /// aborted the process. The module is told afterwards, once.
    #[test]
    fn a_waiting_thread_that_is_collected_has_its_module_told_afterwards() {
        let lua = crate::engine::make_bare_engine().unwrap();
        let thread = lua.create_thread(never(&lua)).unwrap();
        poll_once_and_drop(thread.into_async::<()>(()).unwrap());
        for _ in 0..4 {
            lua.gc_collect().unwrap();
        }
        assert_eq!(cancelled(&lua), 0, "nothing enters the VM as it collects");
        settle(&lua);
        assert_eq!(cancelled(&lua), 1);
        settle(&lua);
        assert_eq!(cancelled(&lua), 1, "a module is told once");
    }

    /// An embedder that drops the call itself (a request that timed out): the next call of a module tells of it.
    #[test]
    fn a_dropped_call_has_its_module_told_before_the_next_call_starts() {
        let lua = crate::engine::make_bare_engine().unwrap();
        let never = never(&lua);
        poll_once_and_drop(never.call_async::<()>(()));
        poll_once_and_drop(never.call_async::<()>(()));
        assert_eq!(cancelled(&lua), 1);
    }
}
