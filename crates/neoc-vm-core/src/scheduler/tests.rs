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

// ---- a task's outcome ----

/// The first line of what `await` gave, as the scripts below log it.
const SAY: &str = r#"
log = {}
function say(kind, value)
    table.insert(log, kind .. " " .. string.match(tostring(value), "^[^\n]*"))
end
"#;

/// A task's outcome is what its function returned, what it raised, or that it was cancelled, and asking again answers
/// at once; a failure the script awaits in the slice it happened in is not said, and does not count.
#[test]
fn a_tasks_outcome_is_what_it_returned_raised_or_that_it_was_cancelled() {
    let lua = engine();
    let source = format!(
        r#"{SAY}
        local returned = spawn(function(a, b) wait() return a + b end, 1, 2)
        local failed = spawn(function() error("broke", 0) end)
        say(await(failed))
        local cancelled = delay(5, function() end)
        assert(cancelled:cancel())
        assert(not cancelled:cancel())
        table.insert(log, tostring(returned:done()))
        say(await(returned))
        say(await(returned))
        say(await(cancelled))
        table.insert(log, tostring(returned:done()))
        "#
    );
    run(&lua, &source).expect("run");
    assert_eq!(
        log(&lua),
        ["failed runtime error: broke", "false", "returned 3", "returned 3", "cancelled nil", "true"]
    );
    let scheduler = lua.app_data_ref::<Scheduler>().expect("scheduler");
    scheduler.wait_all();
    assert!(!scheduler.had_task_errors(), "an awaited failure counted");
}

/// A failure nothing awaits is said on stderr at the end of the step it happened in, and counts for the exit status;
/// [`Scheduler::wait_all`] does not say it again.
#[test]
fn a_failure_nothing_awaits_is_said_and_counts() {
    let lua = engine();
    run(&lua, r#"defer(function() error("nobody waits for this") end) wait(0.01)"#).expect("run");
    let scheduler = lua.app_data_ref::<Scheduler>().expect("scheduler");
    assert!(scheduler.had_task_errors());
    let failed = shared_of(&lua)
        .tasks
        .lock()
        .items
        .iter()
        .any(|task| task.unobserved_error().is_some_and(|(_, said)| said));
    assert!(failed, "the failure was not marked as said");
    scheduler.wait_all();
    assert!(scheduler.had_task_errors());
}

/// Where the embedder takes the engine's log lines, a failure nothing awaits is said there at once, as one line of
/// JSON without the stack, and counts.
#[test]
fn a_failure_nothing_awaits_goes_to_the_embedders_log() {
    let lua = engine();
    let lines = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let sink = lines.clone();
    crate::log_sink::set_log_sink(
        &lua,
        Arc::new(move |level: &str, line: &str| sink.lock().push(format!("{level} {line}"))),
    );
    run(&lua, r#"spawn(function() error("the feed went away") end)"#).expect("run");
    let lines = lines.lock().clone();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (level, line) = lines[0].split_once(' ').expect("level");
    assert_eq!(level, "error");
    let line: serde_json::Value = serde_json::from_str(line).expect("json");
    assert_eq!(line["msg"], "a background task failed");
    assert!(line["error"].as_str().is_some_and(|error| error.ends_with("the feed went away")), "{line}");
    assert!(!line["error"].as_str().unwrap_or_default().contains("stack traceback"), "{line}");
    assert!(lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors());
}

/// The stack is cut from a failure's log line.
#[test]
fn a_failed_tasks_log_line_leaves_the_stack_out() {
    let line: serde_json::Value =
        serde_json::from_str(&failed_task_line("main.luau:1: broke\nstack traceback:\n  [C]: in ?"))
            .expect("json");
    assert_eq!(
        line,
        serde_json::json!({ "level": "error", "msg": "a background task failed", "error": "main.luau:1: broke" })
    );
}

/// A failure not yet said when the embedder is done with the script (no loop ever took it in: the script ran outside a
/// runtime) is said by [`Scheduler::wait_all`] and counts; a task still running, or one that returned, is not a
/// failure.
#[test]
fn wait_all_says_the_failures_not_said_yet() {
    let lua = engine();
    lua.load(
        r#"
        spawn(function() error("said at the end") end)
        spawn(function() return 1 end)
        spawn(function() coroutine.yield() end)
        "#,
    )
    .set_name("@main.luau")
    .exec()
    .expect("exec");
    let scheduler = lua.app_data_ref::<Scheduler>().expect("scheduler");
    assert!(!scheduler.had_task_errors(), "the failure counted before it was said");
    scheduler.wait_all();
    assert!(scheduler.had_task_errors());
}

/// A shut-down script starts no task: one asked for is cancelled on the spot, whichever way it was asked for.
#[test]
fn a_shut_down_script_starts_no_task() {
    let life = Life::new();
    let lua = crate::make_engine_in(life.clone()).expect("engine");
    install(&lua);
    life.shutdown();
    let outcomes: Vec<bool> = lua
        .load(
            r"
            log = {}
            local tasks = { spawn(function() log[1] = 1 end), defer(function() end), delay(0, function() end) }
            local done = {}
            for i, t in tasks do done[i] = t:done() end
            return done
            ",
        )
        .eval()
        .expect("eval");
    assert_eq!(outcomes, [true, true, true]);
    assert_eq!(lua.load("return #log").eval::<i64>().expect("log"), 0);
}

// ---- timers ----

/// A delayed task runs once its time has come, with its arguments; one cancelled before then never runs, and the run
/// does not wait for it.
#[test]
fn a_delayed_task_runs_once_its_time_has_come_unless_cancelled() {
    let lua = engine();
    let started = std::time::Instant::now();
    run(
        &lua,
        r#"
        log = {}
        delay(0.02, function(word) table.insert(log, "late " .. word) end, "but here")
        local never = delay(5, function() table.insert(log, "never") end)
        assert(never:cancel())
        table.insert(log, "main")
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["main", "late but here"]);
    assert!(started.elapsed() < Duration::from_secs(4), "the run waited for a cancelled delay");
}

/// Each `@lute/task` delay of a thread is a resume of its own, in the order of their deadlines, whatever the thread
/// waits on meanwhile; closing the thread drops its delays.
#[test]
fn two_delays_of_one_thread_resume_it_twice_and_closing_it_drops_them() {
    let lua = engine();
    let started = std::time::Instant::now();
    run(
        &lua,
        r#"
        log = {}
        local co = coroutine.create(function(...)
            table.insert(log, "first " .. table.concat({ ... }, ","))
            while true do
                table.insert(log, "again " .. table.concat({ coroutine.yield() }, ","))
            end
        end)
        lute_delay(0.04, co, "b")
        lute_delay(0.02, co, "a")
        local closed = coroutine.create(function() table.insert(log, "never") end)
        lute_delay(5, closed)
        lute_delay(6, closed)
        coroutine.close(closed)
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["first a", "again b"]);
    assert!(started.elapsed() < Duration::from_secs(4), "the run waited for a closed thread's delays");
}

/// A thread closed while it waits on a timer takes the timer out: the run does not wait for it.
#[test]
fn a_thread_closed_while_it_waits_takes_its_timer_out() {
    let lua = engine();
    let started = std::time::Instant::now();
    run(
        &lua,
        r#"
        log = {}
        local th = lute_spawn(function() wait(5) table.insert(log, "never") end)
        coroutine.close(th)
        "#,
    )
    .expect("run");
    assert!(log(&lua).is_empty());
    assert!(shared_of(&lua).state.lock().timers.is_empty());
    assert!(started.elapsed() < Duration::from_secs(4), "the run waited for a closed thread's timer");
}

/// In an engine with no scheduler, a wait is tokio's sleep.
#[test]
fn a_wait_without_a_scheduler_is_tokios_sleep() {
    let lua = crate::engine::make_bare_engine().expect("engine");
    assert!(!installed(&lua));
    let started = std::time::Instant::now();
    runtime().block_on(async { sleep(&lua, Duration::from_millis(20)).await });
    assert!(started.elapsed() >= Duration::from_millis(20));
}

/// Timers due at the same instant fire in the order they were made, those taken out meanwhile left out.
#[test]
fn timers_due_at_the_same_instant_fire_in_the_order_they_were_made() {
    let lua = engine();
    let threads: Vec<Thread> = (0..6)
        .map(|_| lua.create_thread(lua.create_function(|_, ()| Ok(())).expect("f")).expect("thread"))
        .collect();
    let mut timers = Timers::default();
    let at = Instant::now();
    for (id, thread) in (1..).zip(&threads) {
        let ready = Ready::new(Managed::new(thread.clone(), Kind::Lute), MultiValue::new());
        timers.insert((at, id), Timer::Resume(ready));
    }
    // a waker's timer and a thread's timer at the same instant, made last, and the even resumes taken out
    timers.insert((at, 7), Timer::Waker(futures::task::noop_waker()));
    timers.insert((at, 8), Timer::Thread { key: key(&threads[0]), generation: 1 });
    for id in [2, 4, 6] {
        assert!(matches!(timers.remove(&(at, id)), Some(Timer::Resume(_))));
    }
    assert!(timers.remove(&(at, 2)).is_none());
    assert!(timers.get_mut(&(at, 7)).is_some());
    assert_eq!(timers.next_deadline(), Some(at));
    assert!(timers.pop_due(at - Duration::from_millis(1)).is_none(), "a timer fired before its time");
    let mut fired = Vec::new();
    while let Some(timer) = timers.pop_due(at) {
        fired.push(match timer {
            Timer::Resume(ready) => {
                threads.iter().position(|thread| *thread == ready.managed.thread).expect("thread")
            }
            Timer::Waker(_) => 70,
            Timer::Thread { .. } => 80,
        });
    }
    assert_eq!(fired, [0, 2, 4, 70, 80]);
    assert!(timers.is_empty());
    assert!(timers.resumes.is_empty(), "the index of the resumes kept what fired");
}

// ---- live handles and their callbacks ----

/// `watch(f)` holds a handle whose callback is `f` and hands its [`Callbacks`] to the test; `unhold()` lets the handle
/// go (on the VM's thread, as a native module's close does).
fn with_hold(lua: &Lua) -> std::sync::mpsc::Receiver<Callbacks> {
    let (give, given) = std::sync::mpsc::channel();
    let held: Arc<parking_lot::Mutex<Option<Hold>>> = Arc::default();
    let keep = held.clone();
    let watch = lua
        .create_function(move |lua, callback: Function| {
            let (handle, callbacks) = hold(lua, callback)?;
            *keep.lock() = Some(handle);
            give.send(callbacks).map_err(mlua::Error::external)
        })
        .expect("watch");
    let unhold = lua
        .create_function(move |_, ()| {
            drop(held.lock().take());
            Ok(())
        })
        .expect("unhold");
    lua.globals().set("watch", watch).expect("global");
    lua.globals().set("unhold", unhold).expect("global");
    given
}

/// The arguments of a callback: one word.
fn word(text: &'static str) -> impl FnOnce(&Lua) -> mlua::Result<MultiValue> + Send + 'static {
    move |lua| Ok(MultiValue::from_vec(vec![Value::String(lua.create_string(text)?)]))
}

/// A held handle keeps the run going; each call of its callbacks, made from another thread, runs the callback on a
/// thread of its own with the arguments built in its turn. Once the handle is let go of, the run ends, and a call that
/// comes later is dropped; a call once the engine is gone does nothing.
#[test]
fn a_held_handle_keeps_the_run_going_and_calls_back_in_turn() {
    let lua = engine();
    let given = with_hold(&lua);
    let caller = std::thread::spawn(move || {
        let callbacks = given.recv().expect("callbacks");
        callbacks.call(word("one"));
        callbacks.call(word("two"));
        callbacks
    });
    let late = lua.create_function(|_, ()| Ok(())).expect("late");
    lua.globals().set("late", late).expect("global");
    run(
        &lua,
        r"
        log = {}
        watch(function(word) table.insert(log, word) end)
        while #log < 2 do
            wait(0.005)
        end
        unhold()
        ",
    )
    .expect("run");
    let callbacks = caller.join().expect("caller");
    // a call after the handle was let go of is taken in by the next step, and dropped there
    callbacks.call(word("late"));
    run(&lua, "wait()").expect("run");
    assert_eq!(log(&lua), ["one", "two"]);
    drop(lua);
    let built = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = built.clone();
    callbacks.call(move |_| {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(MultiValue::new())
    });
    assert!(!built.load(std::sync::atomic::Ordering::SeqCst), "a call built its arguments with no engine");
}

/// A callback whose arguments cannot be built, or whose building panics, fails the step: a run ends with the error.
#[test]
fn a_callback_whose_arguments_fail_ends_the_run_with_the_error() {
    for (how, fails) in [("raised", false), ("panicked", true)] {
        let lua = engine();
        let given = with_hold(&lua);
        let caller = std::thread::spawn(move || {
            let callbacks = given.recv().expect("callbacks");
            callbacks.call(move |_| {
                assert!(!fails, "building panicked");
                Err(mlua::Error::runtime("no arguments here"))
            });
            callbacks
        });
        let error = run(&lua, "watch(function() end) wait(5)").expect_err(how).to_string();
        drop(caller.join().expect("caller"));
        let want = if fails { "a host function panicked: building panicked" } else { "no arguments here" };
        assert!(error.contains(want), "{how}: {error}");
    }
}

/// A call whose future panics when it is let go of.
struct PanicsWhenDropped;

impl Drop for PanicsWhenDropped {
    fn drop(&mut self) {
        panic!("letting go of the call broke");
    }
}

/// `stuck()`: a host call that never ends and panics when it is let go of.
fn with_stuck(lua: &Lua) {
    let stuck = crate::lifecycle::async_function(lua, Role::Wait, |_, ()| {
        let guard = PanicsWhenDropped;
        async move {
            let _guard = guard;
            std::future::pending::<()>().await;
            Ok(())
        }
    })
    .expect("stuck");
    lua.globals().set("stuck", stuck).expect("global");
}

/// A task that cancels itself, then waits in a call, has the call let go of in the step it stopped in.
const CANCELLED_IN_A_CALL: &str = r#"
log = {}
local t
t = spawn(function() wait() assert(t:cancel()) stuck() end)
defer(function() wait(0.02) table.insert(log, "after") end)
"#;

/// A panic in a step (here a native call that panics as it is let go of) ends a run with the panic's message.
#[test]
fn a_panic_in_a_step_ends_a_run_with_its_message() {
    let lua = engine();
    with_stuck(&lua);
    let error = run(&lua, CANCELLED_IN_A_CALL).expect_err("panicked").to_string();
    assert!(error.contains("a host function panicked: letting go of the call broke"), "{error}");
}

// ---- an engine the embedder drives ----

/// A panic in a step of an engine the embedder drives is said, and the loop goes on.
#[test]
fn a_panic_in_a_step_of_a_driven_engine_is_said_and_the_loop_goes_on() {
    let lua = engine();
    with_stuck(&lua);
    drive_until(&lua, CANCELLED_IN_A_CALL, "return #log == 1");
    assert_eq!(log(&lua), ["after"]);
}

/// Run `source` as an embedder does (`exec_async`): the scheduler's threads run on a loop of the engine's own; then
/// wait until `done` says so.
fn drive_until(lua: &Lua, source: &str, done: &str) {
    runtime().block_on(async {
        lua.load(source).set_name("@main.luau").exec_async().await.expect("exec");
        tokio::time::timeout(Duration::from_secs(10), async {
            while !lua.load(done).eval::<bool>().expect("done") {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the engine's loop finished the work");
    });
}

/// In an engine the embedder drives, the scheduler's own loop runs the threads the script left; `defer_self` in the
/// main chunk, which the scheduler does not resume, waits for the next turn instead of queueing it.
#[test]
fn an_engine_the_embedder_drives_runs_its_threads_on_a_loop_of_its_own() {
    let lua = engine();
    drive_until(
        &lua,
        r#"
        log = {}
        defer(function() table.insert(log, "other") end)
        table.insert(log, "before")
        defer_self()
        table.insert(log, "after")
        defer(function() wait(0.01) table.insert(log, "deferred") end)
        "#,
        "return #log == 4",
    );
    assert_eq!(log(&lua), ["before", "other", "after", "deferred"]);
}

/// A step that fails in an engine the embedder drives is said, and the loop goes on with the work after it.
#[test]
fn a_step_that_fails_in_a_driven_engine_is_said_and_the_loop_goes_on() {
    for fails in [false, true] {
        let lua = engine();
        let given = with_hold(&lua);
        let source = "log = {} watch(function(word) table.insert(log, word) end)";
        runtime().block_on(async {
            lua.load(source).exec_async().await.expect("exec");
            let callbacks = given.recv().expect("callbacks");
            callbacks.call(move |_| {
                assert!(!fails, "building panicked");
                Err(mlua::Error::runtime("no arguments here"))
            });
            callbacks.call(word("after"));
            tokio::time::timeout(Duration::from_secs(10), async {
                while log(&lua).is_empty() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .expect("the loop went on after the failed step");
        });
        assert_eq!(log(&lua), ["after"]);
    }
}

/// The loop of a driven engine ends once the engine or its scheduler is gone, and a step of a scheduler that is gone
/// does nothing.
#[test]
fn the_loop_ends_once_the_engine_or_its_scheduler_is_gone() {
    let lua = engine();
    let scheduler = Scheduler::default();
    let step = step_function(&lua, &scheduler.shared).expect("step");
    assert!(Arc::ptr_eq(&scheduler.shared, &scheduler.shared));
    assert_eq!(
        step_function(&lua, &scheduler.shared).expect("again"),
        step,
        "the step function was made twice"
    );
    let weak = Arc::downgrade(&scheduler.shared);
    drop(scheduler);
    assert!(!step.call::<bool>(()).expect("step"), "a step of a scheduler that is gone ran");
    runtime().block_on(async {
        tokio::time::timeout(Duration::from_secs(5), drive(lua.weak(), weak, step.clone()))
            .await
            .expect("the loop of a scheduler that is gone ended");
        let gone = Lua::new();
        let weak_lua = gone.weak();
        drop(gone);
        let live = Scheduler::new();
        tokio::time::timeout(Duration::from_secs(5), drive(weak_lua, Arc::downgrade(&live.shared), step))
            .await
            .expect("the loop of an engine that is gone ended");
    });
}

// ---- a run ----

/// A run ends with what the main chunk raised, at once.
#[test]
fn a_run_ends_with_what_the_main_chunk_raised() {
    let lua = engine();
    let started = std::time::Instant::now();
    let error =
        run(&lua, r#"spawn(function() wait(5) end) error("the main chunk broke")"#).expect_err("raised");
    assert!(error.to_string().contains("the main chunk broke"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(4), "the run waited for the threads left");
}

/// A run ends when its script is shut down, whatever still waits.
#[test]
fn a_run_ends_when_its_script_is_shut_down() {
    let life = Life::new();
    let lua = crate::make_engine_in(life.clone()).expect("engine");
    install(&lua);
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        life.shutdown();
    });
    let started = std::time::Instant::now();
    run(&lua, "log = {} wait(5) table.insert(log, 'never')").expect("run");
    stopper.join().expect("stopper");
    assert!(log(&lua).is_empty());
    assert!(started.elapsed() < Duration::from_secs(4), "the run outlived its script");
}

/// Each run of an engine uses the one step function the engine has.
#[test]
fn a_second_run_of_an_engine_reuses_its_step() {
    let lua = engine();
    run(&lua, "log = { 'first' }").expect("first");
    run(&lua, "table.insert(log, 'second')").expect("second");
    assert_eq!(log(&lua), ["first", "second"]);
}

// ---- threads of @lute/task ----

/// A thread of `@lute/task` that fails is said at once, its message then its stack, where the engine's log lines go
/// or on stderr, and counts; so is one whose host function raised an error that is not a message, and one whose host
/// function panicked. A thread that returns is over.
#[test]
fn a_failing_lute_thread_is_said_and_counts() {
    let lua = engine();
    let lines = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let sink = lines.clone();
    crate::log_sink::set_log_sink(
        &lua,
        Arc::new(move |_: &str, line: &str| sink.lock().push(line.to_owned())),
    );
    let external = lua
        .create_function(|_, ()| -> mlua::Result<()> {
            Err(mlua::Error::external(std::io::Error::other("not a message")))
        })
        .expect("external");
    let panics = lua
        .create_function(|_, ()| -> mlua::Result<()> { panic!("the host function broke") })
        .expect("panics");
    lua.globals().set("external", external).expect("global");
    lua.globals().set("panics", panics).expect("global");
    run(
        &lua,
        r#"
        lute_spawn(function() error("plain") end)
        lute_defer(function() external() end)
        lute_defer(function() panics() end)
        lute_spawn(function() return 1 end)
        "#,
    )
    .expect("run");
    let errors: Vec<String> = lines
        .lock()
        .iter()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).expect("json")["error"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors[0].ends_with("plain"), "{errors:?}");
    assert!(errors[1].contains("not a message"), "{errors:?}");
    assert!(errors[2].contains("the host function broke"), "{errors:?}");
    assert!(lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors());

    // with no log sink, on stderr; it still counts
    let lua = engine();
    run(&lua, r#"lute_spawn(function() error("on stderr") end)"#).expect("run");
    assert!(lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors());
}

/// A thread that cannot be resumed (it has ended) is passed over when the scheduler is asked to resume it.
#[test]
fn a_dead_thread_asked_to_resume_is_passed_over() {
    let lua = engine();
    run(
        &lua,
        r#"
        log = {}
        local dead = coroutine.create(function() table.insert(log, "ran") end)
        coroutine.resume(dead)
        lute_spawn(dead)
        lute_defer(dead)
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["ran"]);
    assert!(!lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors());
}

/// A thread the script closes leaves the scheduler wherever it is: waiting in a call, queued, or not known to it.
#[test]
fn a_thread_the_script_closes_leaves_the_scheduler_wherever_it_is() {
    let lua = engine();
    run(
        &lua,
        r#"
        log = {}
        local waiting = lute_spawn(function() wait(5) table.insert(log, "never") end)
        local deferred = lute_defer(function() table.insert(log, "never") end)
        local unknown = coroutine.create(function() end)
        for _, th in { waiting, deferred, unknown } do
            coroutine.close(th)
        end
        table.insert(log, parked() .. " " .. queued())
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["0 0"]);
}

/// A wake by value (a future that hands its waker on, then wakes it) queues the thread as a wake by reference does.
#[test]
fn a_wake_by_value_queues_the_thread() {
    let lua = engine();
    let once = crate::lifecycle::async_function(&lua, Role::Wait, |_, ()| {
        let mut woken = false;
        std::future::poll_fn(move |cx| {
            if woken {
                return std::task::Poll::Ready(Ok("woken"));
            }
            woken = true;
            let waker = cx.waker().clone();
            std::thread::spawn(move || waker.wake());
            std::task::Poll::Pending
        })
    })
    .expect("once");
    lua.globals().set("once", once).expect("global");
    run(&lua, "log = {} lute_spawn(function() table.insert(log, once()) end)").expect("run");
    assert_eq!(log(&lua), ["woken"]);
}

// ---- the close wrapper ----

/// `coroutine.close` is wrapped once, in the globals and in the engine's frozen copy of them; an engine whose
/// `coroutine` is missing or has no `close` is left as it is; an engine with no scheduler is refused.
#[test]
fn coroutine_close_is_wrapped_once_where_it_can_be() {
    let lua = engine();
    let wrapped: Function = lua.load("return coroutine.close").eval().expect("close");
    install_close(&lua).expect("again");
    assert_eq!(
        lua.load("return coroutine.close").eval::<Function>().expect("close"),
        wrapped,
        "wrapped twice"
    );
    let copy: mlua::Table =
        crate::engine::built_ins(&lua).expect("built-ins").get("coroutine").expect("copy");
    assert_eq!(copy.get::<Function>("close").expect("close"), wrapped, "the frozen copy kept Luau's own");

    for setup in ["coroutine = nil", "coroutine = {}"] {
        let lua = Lua::new();
        lua.set_app_data(Scheduler::new());
        lua.load(setup).exec().expect("setup");
        install_close(&lua).expect("left as it is");
        assert!(shared_of(&lua).close.get().is_none(), "{setup}: a close was kept");
    }

    let error = install_close(&Lua::new()).expect_err("no scheduler").to_string();
    assert!(error.contains("no task scheduler"), "{error}");
}

/// In an engine with no frozen copy of its built-ins (one the engine factory did not make), only the globals'
/// `coroutine.close` is wrapped; once its scheduler is gone, the wrapper still closes threads.
#[test]
fn the_close_wrapper_works_without_a_frozen_copy_and_after_its_scheduler() {
    let lua = Lua::new();
    lua.set_app_data(Scheduler::new());
    let luau: Function = lua.load("return coroutine.close").eval().expect("close");
    install_close(&lua).expect("wrapped");
    let wrapped: Function = lua.load("return coroutine.close").eval().expect("close");
    assert_ne!(wrapped, luau, "the globals' close was not wrapped");
    let weak = Arc::downgrade(&shared_of(&lua));
    lua.set_app_data(Scheduler::new());
    assert!(weak.upgrade().is_none(), "the first scheduler outlived its engine's app data");
    let status: String = lua
        .load("local co = coroutine.create(function() coroutine.yield() end) coroutine.resume(co) coroutine.close(co) return coroutine.status(co)")
        .eval()
        .expect("closed");
    assert_eq!(status, "dead");
}

// ---- after the engine ----

/// What outlives the engine does nothing once it is gone: a task's cancel (which still says it cancelled it), a wake of
/// a call, a held handle let go of.
#[test]
fn what_outlives_the_engine_does_nothing_once_it_is_gone() {
    let lua = engine();
    let holds: Arc<parking_lot::Mutex<Vec<Hold>>> = Arc::default();
    let held = holds.clone();
    let watch = lua
        .create_function(move |lua, callback: Function| {
            held.lock().push(hold(lua, callback)?.0);
            Ok(())
        })
        .expect("watch");
    lua.globals().set("watch", watch).expect("global");
    let wakers: Arc<parking_lot::Mutex<Option<std::task::Waker>>> = Arc::default();
    let stash = wakers.clone();
    let pending = crate::lifecycle::async_function(&lua, Role::Wait, move |_, ()| {
        let stash = stash.clone();
        std::future::poll_fn(move |cx| {
            *stash.lock() = Some(cx.waker().clone());
            std::task::Poll::<mlua::Result<()>>::Pending
        })
    })
    .expect("pending");
    lua.globals().set("pending", pending).expect("global");
    let tasks: Arc<parking_lot::Mutex<Vec<TaskHandle>>> = Arc::default();
    let keep = tasks.clone();
    let task_of = lua
        .create_function(move |_, task: AnyUserData| {
            keep.lock().push(task.borrow::<Task>()?.0.clone());
            Ok(())
        })
        .expect("task_of");
    lua.globals().set("keep", task_of).expect("global");
    lua.load(
        r"
        keep(defer(function() end))
        lute_spawn(function() pending() end)
        watch(function() end)
        ",
    )
    .exec()
    .expect("exec");
    let weak = Arc::downgrade(&shared_of(&lua));
    drop(lua);
    assert!(weak.upgrade().is_none(), "the scheduler outlived its engine");
    let task = tasks.lock().pop().expect("task");
    assert!(task.cancel(), "a task that never ran was not cancelled");
    assert!(task.is_finished());
    wakers.lock().take().expect("a waker").wake();
    assert_eq!(holds.lock().len(), 1);
    holds.lock().clear();
}

/// A thread a wake put in the queue still waits in its call (a wake says the call can be polled again, not that it has
/// ended): closing it before its turn lets go of the call at once.
#[test]
fn a_thread_a_wake_queued_lets_go_of_its_call_when_closed_before_its_turn() {
    let lua = engine();
    let dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = dropped.clone();
    // `spin()`: a call that wakes itself at every poll and never ends
    let spin = crate::lifecycle::async_function(&lua, Role::Wait, move |_, ()| {
        let guard = SetWhenDropped(flag.clone());
        async move {
            let _guard = guard;
            std::future::poll_fn(|cx| {
                cx.waker().wake_by_ref();
                std::task::Poll::<()>::Pending
            })
            .await;
            Ok(())
        }
    })
    .expect("spin");
    lua.globals().set("spin", spin).expect("global");
    let probe = dropped.clone();
    let is_dropped = lua
        .create_function(move |_, ()| Ok(probe.load(std::sync::atomic::Ordering::SeqCst)))
        .expect("dropped");
    lua.globals().set("dropped", is_dropped).expect("global");
    run(
        &lua,
        r#"
        log = {}
        local th = lute_spawn(function() spin() end)
        -- runs after the wake has queued `th`, before `th`'s turn
        lute_defer(function()
            table.insert(log, queued() .. " " .. tostring(dropped()))
            coroutine.close(th)
            table.insert(log, queued() .. " " .. tostring(dropped()))
        end)
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["1 false", "0 true"]);
}

/// Sets its flag when it is dropped.
struct SetWhenDropped(Arc<std::sync::atomic::AtomicBool>);

impl Drop for SetWhenDropped {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A thread the script resumed itself while it was parked in a call, and that ended there (the call failed), leaves
/// the scheduler when the run next looks for work: the run does not wait for it.
#[test]
fn a_parked_thread_that_ended_where_the_script_resumed_it_leaves_the_run() {
    let lua = engine();
    // `flaky()`: pending at its first poll, without a wake; failed at its second
    let flaky = crate::lifecycle::async_function(&lua, Role::Wait, |_, ()| {
        let mut polled = false;
        std::future::poll_fn(move |_| {
            if polled {
                return std::task::Poll::Ready(Err::<(), _>(mlua::Error::runtime(
                    "failed at its second poll",
                )));
            }
            polled = true;
            std::task::Poll::Pending
        })
    })
    .expect("flaky");
    lua.globals().set("flaky", flaky).expect("global");
    run(
        &lua,
        r#"
        log = {}
        local th = lute_spawn(function() flaky() end)
        table.insert(log, parked() .. " " .. coroutine.status(th))
        local ok, err = coroutine.resume(th)
        table.insert(log, tostring(ok) .. " " .. tostring(string.find(tostring(err), "failed at its second poll") ~= nil))
        table.insert(log, parked() .. " " .. coroutine.status(th))
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["1 suspended", "false true", "0 dead"]);
    assert!(shared_of(&lua).state.lock().parked.is_empty(), "the ended thread was kept");
}

/// Closing a thread that waits in a yielding `require` whose module waits at its top level lets go of the module's
/// wait: the run does not wait for it, and the module never goes on.
#[test]
fn closing_a_thread_in_a_require_lets_go_of_the_modules_wait() {
    let lua = engine();
    crate::package::install_yielding_require(&lua).expect("require");
    let started = std::time::Instant::now();
    run(
        &lua,
        r#"
        log = {}
        table.insert(package.loaders, 1, function(name)
            if name == "slow" then
                return function()
                    wait(5)
                    table.insert(log, "never")
                    return {}
                end
            end
            return nil
        end)
        local th = lute_spawn(function() require("slow") end)
        table.insert(log, tostring(parked() >= 1))
        coroutine.close(th)
        "#,
    )
    .expect("run");
    assert_eq!(log(&lua), ["true"]);
    assert!(shared_of(&lua).state.lock().parked.is_empty(), "the ended thread was kept");
    assert!(shared_of(&lua).state.lock().timers.is_empty(), "its wait was kept");
    assert!(started.elapsed() < Duration::from_secs(4), "the run waited for the module");
}

/// What a call holds, let go of: says so.
struct Released(Arc<std::sync::atomic::AtomicBool>);

impl Release for Released {
    fn release(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// A parked thread that ended where the scheduler did not see it (mlua ends a thread of its own whose call is dropped,
/// as a yielding `require`'s is) is dropped when a run next looks for work: a task's ends as cancelled, what it waited
/// on is let go of, and the run is not kept going by it.
#[test]
fn a_run_drops_a_parked_thread_that_ended_unseen() {
    let lua = engine();
    let shared = shared_of(&lua);
    let ended = lua.create_thread(lua.load("return 1").into_function().expect("chunk")).expect("thread");
    ended.resume::<()>(()).expect("ended");
    let task = Arc::new(TaskInner::new(None));
    let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let call: Arc<dyn Release> = Arc::new(Released(released.clone()));
    let parked = Parked {
        managed: Managed::new(ended, Kind::Task(task.clone())),
        generation: 1,
        wait: Waiting::Native(Some(call)),
    };
    drop(shared.state.lock().park(parked));
    assert!(!work_left(&lua, &shared), "the ended thread kept the run going");
    assert!(shared.state.lock().parked.is_empty());
    assert!(released.load(std::sync::atomic::Ordering::SeqCst), "its call was kept");
    assert!(matches!(*task.outcome.lock(), Some(Outcome::Cancelled)));
}

// ---- a Rust caller on another OS thread ----

/// `never()`: a call that never ends and never wakes its thread.
fn with_never(lua: &Lua) {
    let never =
        crate::lifecycle::async_function(lua, Role::Wait, |_, ()| std::future::pending::<mlua::Result<()>>())
            .expect("never");
    lua.globals().set("never", never).expect("global");
}

/// A task cancelled by a Rust caller on another OS thread while a run waits for its next event ends the run at once
/// when it was the run's last work: the cancel let go of the task in the call without telling the run, which went on
/// waiting for the deadline of the timer the cancel took out, or for ever when there was none.
#[test]
fn a_run_ends_at_once_when_its_last_task_is_cancelled_from_another_thread() {
    for (how, body) in
        [("on a timer", "hand_out(delay(30, function() end))"), ("in a call", "hand_out(spawn(never))")]
    {
        let lua = engine();
        with_never(&lua);
        let (hand, handed) = std::sync::mpsc::channel::<TaskHandle>();
        let hand_out = lua
            .create_function(move |_, task: AnyUserData| {
                let _ = hand.send(task.borrow::<Task>()?.0.clone());
                Ok(())
            })
            .expect("hand_out");
        lua.globals().set("hand_out", hand_out).expect("global");
        let main = lua.load(body).set_name("@main.luau").into_function().expect("main");
        // told when the run has found work left and goes on to wait for its next event: a cancel after that, with no
        // wake, is one the run never sees (its check for work left is behind it)
        let (idle, idled) = std::sync::mpsc::channel::<()>();
        *shared_of(&lua).idle.lock() = Some(idle);
        // a wake nothing waited for, left over: the run's first wait for an event ends at once on it, and the signal
        // must not come before that wait (the cancel would then be seen by the run's next look for work, not by its
        // wake)
        shared_of(&lua).wake.notify_one();
        let canceller = std::thread::spawn(move || {
            let task = handed.recv_timeout(Duration::from_secs(10)).expect("the task");
            idled.recv_timeout(Duration::from_secs(10)).expect("the run waiting for its next event");
            task.cancel()
        });
        let started = std::time::Instant::now();
        let ended = runtime().block_on(async {
            tokio::time::timeout(Duration::from_secs(10), Scheduler::run(&lua, main)).await
        });
        assert!(canceller.join().expect("the canceller"), "{how}: the task had ended before its cancel");
        let ended =
            ended.unwrap_or_else(|_| panic!("{how}: the run did not end when its last task was cancelled"));
        ended.unwrap_or_else(|error| panic!("{how}: {error}"));
        assert!(started.elapsed() < Duration::from_secs(5), "{how}: the run waited after the cancel");
        assert!(shared_of(&lua).state.lock().task_threads.is_empty(), "{how}: the task's record was kept");
    }
}

/// The run's idle signal, which the cross-thread cancel test waits for, comes once the run's wait for its next event
/// has polled `Pending`, so a cancel after it reaches the run only by waking it. It came before the wait was polled: a
/// wake left over from before (a `Notify` permit) then ended that wait at once, and a fast canceller's cancel was seen
/// by the run's next look for work, not by its wake (story 030's deferred test refinement).
#[test]
fn the_idle_signal_comes_only_once_the_wait_for_the_next_event_is_pending() {
    let lua = engine();
    let shared = shared_of(&lua);
    let (idle, idled) = std::sync::mpsc::channel::<()>();
    *shared.idle.lock() = Some(idle);
    let waker = futures::task::noop_waker();
    let mut cx = Context::from_waker(&waker);
    // a wake nothing waited for, left over
    shared.wake.notify_one();
    let mut first = Box::pin(next_event(&shared));
    assert!(first.as_mut().poll(&mut cx).is_ready(), "the left-over wake ends the first wait at once");
    assert!(idled.try_recv().is_err(), "the idle signal came for a wait that never waited");
    let mut second = Box::pin(next_event(&shared));
    assert!(second.as_mut().poll(&mut cx).is_pending(), "nothing is left to end the second wait");
    assert!(idled.try_recv().is_ok(), "the idle signal did not come for a wait that waits");
    assert!(second.as_mut().poll(&mut cx).is_pending(), "a wait polled again without a wake still waits");
    assert!(idled.try_recv().is_err(), "the idle signal came twice for one wait");
    // what wakes the run after the signal is a wake that comes after it (a cancel's)
    shared.wake.notify_one();
    assert!(second.as_mut().poll(&mut cx).is_ready(), "the wake ends the wait");
}

/// The queue and the timers find a thread's entries by the key its record took when it was made, never in the
/// engine. Closing up the queue's gaps once read each entry's key in the VM with the state locked: a
/// `TaskHandle::cancel` on another OS thread, letting a thread go, then waited for the engine while it held the state,
/// as the VM's thread, holding the engine, waited for the state (`task.defer`), and neither went on. Here another OS
/// thread holds the engine while the queue and the timers queue, take out, close up and pop entries.
#[test]
fn the_queue_and_the_timers_never_enter_the_engine() {
    let lua = engine();
    let body = lua.load("return").into_function().expect("body");
    // the threads stay held here, so nothing the worker drops is a last reference (whose drop locks the engine)
    let threads: Vec<Thread> =
        (0..2 * MIN_COMPACT).map(|_| lua.create_thread(body.clone()).expect("thread")).collect();
    let records: Vec<Managed> =
        threads.iter().map(|thread| Managed::new(thread.clone(), Kind::Lute)).collect();
    let keys: Vec<Key> = records.iter().map(Managed::key).collect();
    let (taking, engine_taken) = std::sync::mpsc::channel::<()>();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let occupy = lua
        .create_function(move |_, ()| {
            let _ = taking.send(());
            let _ = released.recv_timeout(Duration::from_secs(30));
            Ok(())
        })
        .expect("occupy");
    let occupant = std::thread::spawn(move || occupy.call::<()>(()));
    engine_taken.recv_timeout(Duration::from_secs(10)).expect("the engine held");
    let (done, finished) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut queue = ReadyQueue::default();
        let mut timers = Timers::default();
        let at = Instant::now();
        for (n, managed) in (0u64..).zip(&records) {
            queue.push_back(Ready::new(managed.clone(), MultiValue::new()));
            timers.insert((at, n), Timer::Resume(Ready::new(managed.clone(), MultiValue::new())));
        }
        // every other thread's entries taken out: gaps enough to close up
        let mut taken = Vec::new();
        for managed in records.iter().step_by(2) {
            taken.extend(queue.take(managed.key()));
            taken.extend(timers.take_resumes(managed.key()));
        }
        let first = queue.pop_front().map(|ready| ready.managed.key());
        let _ = done.send((first, queue.slots.len(), taken.len()));
        (queue, timers, taken)
    });
    let report = finished.recv_timeout(Duration::from_secs(10));
    let _ = release.send(());
    occupant.join().expect("the occupant").expect("occupy");
    let kept = worker.join().expect("the worker");
    let (first, slots, taken) =
        report.expect("the queue or the timers waited for the engine another thread held");
    assert_eq!(first, Some(keys[1]), "the queue lost its order");
    assert_eq!(slots, MIN_COMPACT - 1, "the gaps were not closed up");
    assert_eq!(taken, 2 * MIN_COMPACT);
    drop(kept);
    drop(threads);
}

/// A task a Rust caller cancels after a step took in the wake that queued it, and before its turn (the cancel marks
/// the task, then waits for the engine the step holds), is let go of in its turn without running, and so is the call
/// it waits in. Its queued entry, which held the call, was gone by then, and the call was once dropped without being
/// let go of: a cancelled stdin read stayed first in line and kept the next reader waiting.
#[test]
fn a_task_cancelled_after_its_wake_was_taken_in_lets_go_of_its_call_in_its_turn() {
    let lua = engine();
    let shared = shared_of(&lua);
    let chunk = lua.load("coroutine.yield() error('ran after its cancel')").into_function().expect("chunk");
    let thread = lua.create_thread(chunk).expect("thread");
    thread.resume::<()>(()).expect("suspended");
    let task = Arc::new(TaskInner::new(None));
    let managed = Managed::new(thread.clone(), Kind::Task(task.clone()));
    let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let call: Arc<dyn Release> = Arc::new(Released(released.clone()));
    {
        let mut state = shared.state.lock();
        state.task_threads.insert(managed.key(), managed.clone());
        state.ready.push_back(Ready { managed, args: MultiValue::new(), release: Some(call) });
    }
    // the first half of the cancel: the task is marked, its thread not let go of yet
    *task.outcome.lock() = Some(Outcome::Cancelled);
    assert!(step(&lua, &shared).expect("step"));
    assert!(released.load(std::sync::atomic::Ordering::SeqCst), "the call it waited in was kept");
    assert_ne!(thread.status(), ThreadStatus::Resumable, "the cancelled task was not closed");
    assert!(shared.state.lock().task_threads.is_empty(), "its record was kept");
    assert!(!lua.app_data_ref::<Scheduler>().expect("scheduler").had_task_errors(), "the cancelled task ran");
}
