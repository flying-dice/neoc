//! The scheduler's unit tests: scripts on an engine whose globals reach the scheduler directly, as `std:task`
//! (`spawn`, `defer`, `delay`, `await`) and `@lute/task` (`lute_spawn`, `lute_defer`, `lute_delay`, `wait`,
//! `defer_self`) reach it, with a few looks inside (`queued`, `records`, `parked`).

use std::sync::Arc;
use std::time::Duration;

use mlua::{AnyUserData, Function, Lua, MultiValue, Thread, UserData, UserDataMethods, Value};

use super::*;
use crate::lifecycle::Role;

/// A `std:task` task, as a script holds it: `t:cancel()`, `t:done()`.
struct Task(TaskHandle);

impl UserData for Task {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("cancel", |_, task, ()| Ok(task.0.cancel()));
        methods.add_method("done", |_, task, ()| Ok(task.0.is_finished()));
    }
}

fn function_of(args: &mut MultiValue) -> mlua::Result<Function> {
    match args.pop_front() {
        Some(Value::Function(body)) => Ok(body),
        _ => Err(mlua::Error::runtime("a function was expected")),
    }
}

/// `@lute/task`'s routine: a new thread for a function, or the thread given.
fn routine(lua: &Lua, args: &mut MultiValue) -> mlua::Result<Thread> {
    match args.pop_front() {
        Some(Value::Function(body)) => lua.create_thread(body),
        Some(Value::Thread(thread)) => Ok(thread),
        _ => Err(mlua::Error::runtime("a thread or a function was expected")),
    }
}

fn seconds(args: &mut MultiValue) -> Duration {
    match args.pop_front() {
        Some(Value::Number(secs)) => Duration::from_secs_f64(secs),
        Some(Value::Integer(secs)) => Duration::from_secs(u64::try_from(secs).unwrap_or(0)),
        _ => Duration::ZERO,
    }
}

const DEFER_SELF: &str = r"
local queue, turn = ...
return function()
    if queue() then
        coroutine.yield()
    else
        turn()
    end
end
";

/// The scheduler's functions as globals of `lua` (see the module's doc).
fn install(lua: &Lua) {
    let globals = lua.globals();
    let set =
        |name: &str, function: mlua::Result<Function>| globals.set(name, function.expect(name)).expect(name);
    set(
        "spawn",
        lua.create_function(|lua, mut args: MultiValue| {
            let body = function_of(&mut args)?;
            Ok(Task(spawn(lua, body, args)?))
        }),
    );
    set(
        "defer",
        lua.create_function(|lua, mut args: MultiValue| {
            let body = function_of(&mut args)?;
            Ok(Task(defer(lua, body, args)?))
        }),
    );
    set(
        "delay",
        lua.create_function(|lua, mut args: MultiValue| {
            let after = seconds(&mut args);
            let body = function_of(&mut args)?;
            Ok(Task(delay(lua, after, body, args)?))
        }),
    );
    // `await(t)`: "returned", its first value; "failed", the error; or "cancelled"
    set(
        "await",
        crate::lifecycle::async_function(lua, Role::Wait, |lua, task: AnyUserData| {
            let handle = task.borrow::<Task>().map(|task| task.0.clone());
            async move {
                Ok(match handle?.outcome().await {
                    Outcome::Returned(values) => {
                        ("returned".to_owned(), values.into_iter().next().unwrap_or(Value::Nil))
                    }
                    Outcome::Failed(error) => ("failed".to_owned(), Value::String(lua.create_string(error)?)),
                    Outcome::Cancelled => ("cancelled".to_owned(), Value::Nil),
                })
            }
        }),
    );
    set(
        "lute_spawn",
        lua.create_function(|lua, mut args: MultiValue| {
            let thread = routine(lua, &mut args)?;
            resume_now(lua, thread.clone(), args)?;
            Ok(thread)
        }),
    );
    set(
        "lute_defer",
        lua.create_function(|lua, mut args: MultiValue| {
            let thread = routine(lua, &mut args)?;
            defer_thread(lua, thread.clone(), args)?;
            Ok(thread)
        }),
    );
    set(
        "lute_delay",
        lua.create_function(|lua, mut args: MultiValue| {
            let after = seconds(&mut args);
            let thread = routine(lua, &mut args)?;
            delay_thread(lua, after, thread.clone(), args)?;
            Ok(thread)
        }),
    );
    set(
        "wait",
        crate::lifecycle::async_function(lua, Role::Timer, |lua, secs: Option<f64>| {
            let timer = sleep(&lua, Duration::from_secs_f64(secs.unwrap_or(0.0)));
            async move {
                timer.await;
                Ok(())
            }
        }),
    );
    let queue = lua.create_function(|lua, ()| defer_current(lua)).expect("queue");
    let turn = crate::lifecycle::async_function(lua, Role::Timer, |_, ()| async {
        next_turn().await;
        Ok(())
    })
    .expect("turn");
    set("defer_self", lua.load(DEFER_SELF).set_name("=defer_self").call((queue, turn)));
    // looks inside
    set("slots", lua.create_function(|lua, ()| Ok(shared(lua)?.state.lock().ready.slots.len())));
    set(
        "queued",
        lua.create_function(|lua, ()| Ok(shared(lua)?.state.lock().ready.slots.iter().flatten().count())),
    );
    set("records", lua.create_function(|lua, ()| Ok(shared(lua)?.state.lock().task_threads.len())));
    set("parked", lua.create_function(|lua, ()| Ok(shared(lua)?.state.lock().parked.len())));
}

/// An engine as `neoc run` makes one, with the scheduler's functions as globals.
fn engine() -> Lua {
    let lua = crate::make_engine().expect("engine");
    install(&lua);
    lua
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime")
}

/// Run `source` as `neoc run` runs a script: the main chunk on the scheduler, until no work is left.
fn run(lua: &Lua, source: &str) -> mlua::Result<()> {
    let main = lua.load(source).set_name("@main.luau").into_function()?;
    runtime().block_on(async {
        tokio::time::timeout(Duration::from_secs(20), Scheduler::run(lua, main)).await.expect("the run ended")
    })
}

fn log(lua: &Lua) -> Vec<String> {
    lua.load("return log").eval().expect("log")
}

/// The engine's scheduler state.
fn shared_of(lua: &Lua) -> Arc<Shared> {
    shared(lua).expect("scheduler")
}

// ---- the queue ----

/// A script that defers threads and closes them before their turn, without ever yielding, does not grow the queue:
/// it once kept a gap for every thread ever deferred (no turn came to pass them over), and the next turn walked them
/// all.
#[test]
fn deferring_and_closing_threads_without_yielding_keeps_the_queue_small() {
    let lua = engine();
    run(
        &lua,
        r#"
        for _ = 1, 100000 do
            coroutine.close(lute_defer(function() error("a closed thread ran") end))
        end
        held = slots()
        "#,
    )
    .expect("run");
    let held: usize = lua.load("return held").eval().expect("held");
    assert!(held < 2 * MIN_COMPACT, "the queue holds {held} slots for no live entry");
    assert!(!lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors());
}

/// Closing up the gaps keeps the order of what is left, a thread queued twice included.
#[test]
fn the_queue_keeps_its_order_when_it_closes_up_its_gaps() {
    let lua = engine();
    run(
        &lua,
        r#"
        log = {}
        local twice = coroutine.create(function()
            table.insert(log, "twice 1")
            coroutine.yield()
            table.insert(log, "twice 2")
        end)
        lute_defer(twice)
        local threads = {}
        for i = 1, 300 do
            threads[i] = lute_defer(function() table.insert(log, tostring(i)) end)
            if i == 150 then
                lute_defer(twice)
            end
        end
        local before = slots()
        for i = 1, 300 do
            if i % 30 ~= 0 then
                coroutine.close(threads[i])
            end
        end
        assert(slots() < before, "the queue was not closed up")
        "#,
    )
    .expect("run");
    assert_eq!(
        log(&lua),
        ["twice 1", "30", "60", "90", "120", "150", "twice 2", "180", "210", "240", "270", "300"]
    );
}

// ---- cancelling a task ----

/// A task the script finished itself (`coroutine.resume`) after it yielded, then cancelled before its queued turn,
/// leaves no record: the record of a thread that had ended was once kept for the life of the engine.
#[test]
fn a_cancelled_task_the_script_finished_itself_leaves_no_record() {
    let lua = engine();
    run(
        &lua,
        r#"
        log = {}
        local th
        local t = spawn(function()
            th = coroutine.running()
            coroutine.yield()
            table.insert(log, "finished by the script")
        end)
        assert(coroutine.resume(th))
        assert(coroutine.status(th) == "dead")
        assert(t:cancel())
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["finished by the script"]);
    assert!(shared_of(&lua).state.lock().task_threads.is_empty(), "the ended task's record was kept");
}

/// A cancelled task is closed in the call, as Lute's `task.cancel` closes its thread: the script cannot resume it
/// again with `coroutine.resume` and have it run on (it once did, and took a chunk of input its wait got). Whether it
/// yielded, waits on a timer or is queued again, it is dead at once, and its record and its places are gone.
#[test]
fn a_cancelled_task_resumed_with_coroutine_resume_does_not_run_on() {
    for (how, body) in
        [("yielded", "coroutine.yield()"), ("waiting", "wait(5)"), ("deferred", "defer_self()")]
    {
        let lua = engine();
        let source = format!(
            r#"
            log = {{}}
            local th
            local t = spawn(function()
                th = coroutine.running()
                {body}
                table.insert(log, "ran after its cancel")
            end)
            assert(t:cancel())
            table.insert(log, coroutine.status(th))
            local ok, err = coroutine.resume(th)
            table.insert(log, tostring(ok) .. " " .. tostring(err))
            table.insert(log, records() .. " " .. parked() .. " " .. queued())
            "#
        );
        run(&lua, &source).unwrap_or_else(|error| panic!("{how}: {error}"));
        assert_eq!(log(&lua), ["dead", "false cannot resume dead coroutine", "0 0 0"], "{how}");
    }
}

/// A task that cancels itself cannot be closed while it runs: it is let go of when it stops, whether it stops at a
/// yield, in a wait, or queued again, and it never runs on.
#[test]
fn a_task_that_cancels_itself_is_let_go_of_when_it_stops() {
    for (how, stop) in [("yields", "coroutine.yield()"), ("waits", "wait(5)"), ("defers", "defer_self()")] {
        let lua = engine();
        // `t` is not set while the task's first slice runs: it cancels itself in its second
        let source = format!(
            r#"
            log = {{}}
            local t
            t = spawn(function()
                wait()
                assert(t:cancel())
                {stop}
                table.insert(log, "ran after its cancel")
            end)
            "#
        );
        let started = std::time::Instant::now();
        run(&lua, &source).unwrap_or_else(|error| panic!("{how}: {error}"));
        assert_eq!(log(&lua), Vec::<String>::new(), "{how}");
        assert!(shared_of(&lua).state.lock().task_threads.is_empty(), "{how}: its record was kept");
        assert!(started.elapsed() < Duration::from_secs(4), "{how}: the run waited for the cancelled task");
    }
}

/// A task that cancels itself in a coroutine the script resumed, and stops there, is closed by the next resume the
/// scheduler is asked for (`task.resume`, `task.spawn` of its thread) instead of running on.
#[test]
fn a_task_that_cancelled_itself_where_the_script_resumed_it_is_closed_when_resumed() {
    let lua = engine();
    run(
        &lua,
        r#"
        log = {}
        local th, t
        t = spawn(function()
            th = coroutine.running()
            coroutine.yield()
            assert(t:cancel())
            coroutine.yield()
            table.insert(log, "ran after its cancel")
        end)
        -- the script resumes the task itself: it cancels itself and yields back here
        assert(coroutine.resume(th))
        table.insert(log, coroutine.status(th))
        lute_spawn(th)
        table.insert(log, coroutine.status(th))
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["suspended", "dead"]);
    assert!(shared_of(&lua).state.lock().task_threads.is_empty());
}
