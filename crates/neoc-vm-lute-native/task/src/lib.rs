//! `@lute/task`, as Lute's `lute/task/src/task.cpp` builds it (`luteopen_task`): a read-only table of `spawn`, `defer`,
//! `resume`, `deferSelf`, `wait` and `delay` over real Luau threads, on neoc's [scheduler](neoc_vm_core::scheduler)
//! (Lute's run loop on tokio).
//!
//! Each behaves as the C++ does where that differs from the `.luau` definitions:
//! - `spawn`, `defer` and `delay` take a function (run on a new thread) or an existing thread, then the arguments to
//!   resume it with, and return the thread. `spawn` and `resume` resume it inside the call until it first stops (a
//!   thread that is not suspended is refused: `cannot resume thread with status running`); a thread that fails there
//!   is reported, not raised, as Lute reports it. `defer` puts it at the back of the scheduler's queue.
//! - `wait` takes nothing, `nil`, a number of seconds or a `Duration` (anything else waits no time, as Lute's switch
//!   falls through), truncated to whole milliseconds, and returns the seconds waited, in whole milliseconds as
//!   libuv's loop clock counts them. `wait()` lets every thread queued before it run first.
//! - `delay` takes a number or a `Duration` (anything else is refused: `invalid type string passed into task.delay`).
//! - `deferSelf` queues the calling thread and yields it.
//!
//! Errors are raised as Lute's are, as plain strings ([`neoc_vm_core::lute::function`]), after the calling line.
//!
//! In a coroutine the script resumes itself (`coroutine.resume`), `wait`, `deferSelf` and the other modules' calls that
//! wait yield it to whoever resumed it, and the scheduler resumes it in its turn, as in Lute: in `neoc run`, and in an
//! engine its embedder drives ([`neoc_vm_core::lute::async_function`]).

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::future::Future;
use std::time::Duration;

use neoc_vm_core::lifecycle::{self, Role};
use neoc_vm_core::lute::{LuteError, LuteResult, async_function, function};
use neoc_vm_core::mlua::{self, Lua, MultiValue, Table, Thread, Value, thread::ThreadStatus};
use neoc_vm_core::scheduler;

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "task", open }
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let task = lua.create_table()?;
    task.raw_set("spawn", function(lua, spawn)?)?;
    task.raw_set("defer", function(lua, defer)?)?;
    task.raw_set("resume", function(lua, resume)?)?;
    task.raw_set("deferSelf", defer_self(lua)?)?;
    task.raw_set("wait", async_function(lua, wait)?)?;
    task.raw_set("delay", function(lua, delay)?)?;
    task.set_readonly(true);
    Ok(task)
}

/// `luaL_error`: the message after the calling line.
fn fail<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Located(message.into()))
}

/// `lua_typename(lua_type(L, index))`: the type of an argument as Luau names it, `no value` when it is absent.
fn type_name(value: Option<&Value>) -> &'static str {
    match value {
        None => "no value",
        // coverage-unit-only: Luau names a light userdata `userdata`, and only the host makes one; a script cannot hand one to `delay`. Unit test: `tests::a_missing_or_host_made_delay_is_named_as_luau_names_it`
        Some(Value::LightUserData(_)) => "userdata",
        Some(value) => value.type_name(),
    }
}

/// The thread `LuaThread` takes from the first argument: a new one for a function, or the thread given; then the
/// arguments to resume it with.
fn routine(lua: &Lua, mut args: MultiValue, caller: &str) -> LuteResult<(Thread, MultiValue)> {
    match args.pop_front() {
        Some(Value::Function(body)) => Ok((lua.create_thread(body)?, args)),
        Some(Value::Thread(thread)) => Ok((thread, args)),
        _ => fail(format!("{caller}: Expected a thread or function as the first argument.")),
    }
}

/// `coroutine.status` of `thread`, as `lua_costatus` names it.
fn status_name(thread: &Thread) -> &'static str {
    match thread.status() {
        // coverage-unit-only: `resume_thread` names a thread only once it has refused it, so a script never finds a suspended one named. Unit test: `tests::a_threads_status_is_named_as_coroutine_status_names_it`
        ThreadStatus::Resumable => "suspended",
        ThreadStatus::Running => "running",
        ThreadStatus::Normal => "normal",
        ThreadStatus::Finished | ThreadStatus::Error => "dead",
    }
}

/// `LuaThread::resume`: a suspended thread is resumed now, until it first stops; anything else is refused.
fn resume_thread(lua: &Lua, thread: Thread, args: MultiValue) -> LuteResult<Thread> {
    if thread.status() != ThreadStatus::Resumable {
        return fail(format!("cannot resume thread with status {}", status_name(&thread)));
    }
    scheduler::resume_now(lua, thread.clone(), args)?;
    Ok(thread)
}

/// `spawn(routine, ...)`: resume the routine now, inside the call, until it first yields; the thread.
fn spawn(lua: &Lua, args: MultiValue) -> LuteResult<Thread> {
    let (thread, args) = routine(lua, args, "task.spawn")?;
    resume_thread(lua, thread, args)
}

/// `defer(routine, ...)`: queue the routine at the back of the scheduler's queue; the thread.
fn defer(lua: &Lua, args: MultiValue) -> LuteResult<Thread> {
    let (thread, args) = routine(lua, args, "task.defer")?;
    scheduler::defer_thread(lua, thread.clone(), args)?;
    Ok(thread)
}

/// `resume(thread, ...)`: resume a thread now, as `spawn` does; a function is refused.
fn resume(lua: &Lua, args: MultiValue) -> LuteResult<Thread> {
    if !matches!(args.front(), Some(Value::Thread(_))) {
        return fail("Expected a thread as the first argument.");
    }
    let (thread, args) = routine(lua, args, "task.resume")?;
    resume_thread(lua, thread, args)
}

/// `deferSelf()` as Luau, so that it yields as Lute's `lua_yield` does (to the scheduler, or to whoever resumed the
/// coroutine): queue the calling thread, then yield it; it goes on in its turn. Outside a scheduler thread (the main
/// chunk of an engine its embedder drives) it waits for the next turn instead. An argument is refused as `luaL_error`
/// refuses it, after the calling line.
const DEFER_SELF: &str = r##"
local select, error, yield, queue, turn = select, error, coroutine.yield, ...
return function(...)
    if select("#", ...) > 0 then
        error("task.deferSelf does not take any arguments", 2)
    end
    if queue() then
        yield()
    else
        turn()
    end
end
"##;

fn defer_self(lua: &Lua) -> mlua::Result<mlua::Function> {
    let queue = lua.create_function(|lua, ()| scheduler::defer_current(lua))?;
    let turn = lifecycle::async_function(lua, Role::Timer, |_, ()| async {
        // coverage-unit-only: only the main chunk of an engine its embedder drives (`exec_async`, as `NeoCloud` does) is not a thread of the scheduler, and the built `neoc` runs every main chunk on the scheduler. Unit test: `tests::defer_self_in_the_main_chunk_of_an_embedded_engine_gives_way_and_goes_on`
        scheduler::next_turn().await;
        Ok(()) // coverage-unit-only: only the main chunk of an engine its embedder drives (`exec_async`, as `NeoCloud` does) is not a thread of the scheduler, and the built `neoc` runs every main chunk on the scheduler. Unit test: `tests::defer_self_in_the_main_chunk_of_an_embedded_engine_gives_way_and_goes_on`
    })?; // coverage-unit-only: only the main chunk of an engine its embedder drives (`exec_async`, as `NeoCloud` does) is not a thread of the scheduler, and the built `neoc` runs every main chunk on the scheduler. Unit test: `tests::defer_self_in_the_main_chunk_of_an_embedded_engine_gives_way_and_goes_on`
    // on the engine's own built-ins: a script that shadowed `coroutine` before it required the module changes nothing
    lua.load(DEFER_SELF)
        .set_name("=task.deferSelf")
        .set_environment(neoc_vm_core::engine::built_ins(lua)?)
        .call((queue, turn))
}

/// Whole milliseconds of `seconds`, as Lute's `static_cast<uint64_t>(seconds * 1000)` reads them (here what is not a
/// number or is negative is none).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn milliseconds(seconds: f64) -> u64 {
    (seconds * 1000.0) as u64
}

/// The milliseconds of a `Duration` argument, or `luaL_checkudata`'s refusal of another userdata, which names the
/// userdata by its `__type` as Luau does (`time.now()` is an `Instant`: `got instant`).
fn duration_milliseconds(value: &Value, index: usize, name: &str) -> LuteResult<u64> {
    match neoc_vm_lute_time::duration_seconds(value) {
        Some(seconds) => Ok(milliseconds(seconds)),
        None => Err(neoc_vm_core::lute::type_error(Some(value), index, name, "duration")),
    }
}

/// `wait(dur?)`: yield the calling thread for `dur` (no time when it is absent); the seconds waited. The wait is a
/// timer of the scheduler's, set in the call, as Lute's is a libuv timer: one of no time fires on the loop's next
/// turn (every thread queued before this one runs first), and timers fire in the order they were set, `delay`'s too.
fn wait(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<f64>> + use<>> {
    let ms = match args.front() {
        Some(Value::Number(seconds)) => milliseconds(*seconds),
        #[allow(clippy::cast_precision_loss)]
        Some(Value::Integer(seconds)) => milliseconds(*seconds as f64),
        Some(value @ Value::UserData(_)) => duration_milliseconds(value, 1, "wait")?,
        _ => 0,
    };
    let start = tokio::time::Instant::now();
    let timer = scheduler::sleep(lua, Duration::from_millis(ms));
    Ok(async move {
        timer.await;
        #[allow(clippy::cast_precision_loss)]
        Ok(start.elapsed().as_millis() as f64 / 1000.0)
    })
}

/// `delay(dur, routine, ...)`: resume the routine with the arguments once `dur` has passed; the thread.
fn delay(lua: &Lua, mut args: MultiValue) -> LuteResult<Thread> {
    let ms = match args.front() {
        Some(Value::Number(seconds)) => milliseconds(*seconds),
        #[allow(clippy::cast_precision_loss)]
        Some(Value::Integer(seconds)) => milliseconds(*seconds as f64),
        Some(value @ Value::UserData(_)) => duration_milliseconds(value, 1, "delay")?,
        other => return fail(format!("invalid type {} passed into task.delay", type_name(other))),
    };
    args.pop_front();
    let (thread, args) = match args.pop_front() {
        Some(Value::Function(body)) => (lua.create_thread(body)?, args),
        Some(Value::Thread(thread)) => (thread, args),
        _ => return fail("can only pass threads or functions to task.spawn"),
    };
    scheduler::delay_thread(lua, Duration::from_millis(ms), thread.clone(), args)?;
    Ok(thread)
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
