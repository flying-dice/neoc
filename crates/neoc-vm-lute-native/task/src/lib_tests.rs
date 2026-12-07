#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::future::Future;

use neoc_vm_core::mlua::{self, Lua};

/// An engine with `task` as a global, made as `neoc run` makes one.
fn lua() -> Lua {
    let lua = neoc_vm_core::make_engine().expect("engine");
    let task = super::open(&lua).expect("task");
    lua.globals().set("task", task).expect("global");
    lua
}

/// Run `source` as `neoc run` runs a script: the main chunk on the scheduler, until no work is left.
async fn run(lua: &Lua, source: &str) -> mlua::Result<()> {
    let main = lua.load(source).set_name("@main.luau").into_function()?;
    neoc_vm_core::scheduler::Scheduler::run(lua, main).await
}

fn log(lua: &Lua) -> Vec<String> {
    lua.load("return log").eval().expect("log")
}

/// `spawn` runs the routine inside the call until its first yield; `defer` queues it; deferred threads
/// interleave at their waits, one turn each, in the order they were queued.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn threads_run_in_lutes_order() {
    let lua = lua();
    run(
        &lua,
        r#"
        log = {}
        local function say(s) table.insert(log, s) end
        task.defer(function() say("a1") task.wait() say("a2") task.wait() say("a3") end)
        task.defer(function() say("b1") task.wait() say("b2") end)
        task.spawn(function() say("s1") task.wait() say("s2") end)
        say("main")
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["s1", "main", "a1", "b1", "s2", "a2", "b2", "a3"]);
}

/// A run lasts until no work is left: a delayed thread and a waiting one finish after the main chunk returns.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_drains() {
    let lua = lua();
    run(
        &lua,
        r#"
        log = {}
        task.delay(0.02, function(x) table.insert(log, "delayed " .. x) end, "arg")
        task.spawn(function() task.wait(0.01) table.insert(log, "waited") end)
        table.insert(log, "main")
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["main", "waited", "delayed arg"]);
}

/// Decision 025: a `delay` of no time made before a `wait()` runs before the wait returns, as Lute's timers fire in
/// the order they were set; and a `wait` made first returns first.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn timers_fire_in_the_order_they_were_set() {
    let lua = lua();
    run(
        &lua,
        r#"
        log = {}
        task.delay(0, function() table.insert(log, "delayed") end)
        task.wait()
        table.insert(log, "waited")
        task.spawn(function() task.wait() table.insert(log, "spawned waited") end)
        task.delay(0, function() table.insert(log, "delayed after") end)
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["delayed", "waited", "spawned waited", "delayed after"]);
}

/// A thread that waits and that something else resumes meanwhile (`task.resume`) waits again on the same call:
/// its wake-up is not lost, and the run ends (it once waited for ever).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_waiting_thread_resumed_by_something_else_still_wakes() {
    let lua = lua();
    let ran = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        run(
            &lua,
            r#"
            log = {}
            local th = task.spawn(function()
                task.wait(0.05)
                table.insert(log, "woke")
                coroutine.yield()
                table.insert(log, "never")
            end)
            task.resume(th)
            table.insert(log, "main end")
            "#,
        ),
    )
    .await;
    ran.expect("the run ended").expect("run");
    assert_eq!(log(&lua), ["main end", "woke"]);
}

/// Decision 025: each `delay` of one thread is a resume of its own, as each of Lute's is a timer of its own: two
/// delays of a coroutine resume it twice, in the order of their deadlines; closing a thread drops its delays.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_delays_of_one_thread_resume_it_twice() {
    let lua = lua();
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
        task.delay(0.04, co, "b")
        task.delay(0.02, co, "a")
        local closed = coroutine.create(function() table.insert(log, "never") end)
        task.delay(5, closed)
        task.delay(6, closed)
        coroutine.close(closed)
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["first a", "again b"]);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "the run waited for a closed thread's delays"
    );
}

/// The thread `spawn` returns waits suspended; `coroutine.close` lets it go and the run ends without waiting for
/// its timer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_thread_leaves_the_run() {
    let lua = lua();
    let started = std::time::Instant::now();
    run(
        &lua,
        r#"
        log = {}
        local t = task.spawn(function() task.wait(5) table.insert(log, "never") end)
        table.insert(log, coroutine.status(t))
        local co = coroutine.create(function(a, b) task.wait(5) end)
        assert(task.defer(co, 1, 2) == co)
        coroutine.close(t)
        coroutine.close(co)
        table.insert(log, coroutine.status(t))
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["suspended", "dead"]);
    assert!(started.elapsed() < std::time::Duration::from_secs(4), "the run waited for a closed thread");
}

/// `wait` returns the seconds waited and takes a Duration; `deferSelf` gives the others a turn.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wait_takes_a_duration_and_defer_self_yields() {
    let lua = lua();
    let time = neoc_vm_lute_time::open(&lua).expect("time");
    lua.globals().set("time", time).expect("global");
    run(
        &lua,
        r#"
        log = {}
        local waited = task.wait(time.duration.milliseconds(20))
        assert(waited >= 0.02 and waited < 1, waited)
        task.defer(function() table.insert(log, "other") end)
        table.insert(log, "before")
        task.deferSelf()
        table.insert(log, "after")
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["before", "other", "after"]);
}

/// In a coroutine the script resumes itself, `wait` and `deferSelf` yield it (with no values) to whoever resumed
/// it, and the scheduler resumes it in its turn, as Lute's loop does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_coroutine_the_script_resumes_yields_to_it_and_the_scheduler_finishes_it() {
    let lua = lua();
    run(
        &lua,
        r##"
        log = {}
        local function say(s) table.insert(log, s) end
        local waiting = coroutine.create(function() say("w1") task.wait(0.01) say("w2") end)
        local deferring = coroutine.create(function() say("d1") task.deferSelf() say("d2") end)
        say(tostring(select("#", coroutine.resume(waiting))))
        say(tostring(select("#", coroutine.resume(deferring))))
        task.defer(function() say("other") end)
        task.wait(0.05)
        say(coroutine.status(waiting) .. " " .. coroutine.status(deferring))
        "##,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["w1", "1", "d1", "1", "d2", "other", "w2", "dead dead"]);
}

/// The same in the main chunk of an engine its embedder drives itself (`exec_async`, as `NeoCloud` does): the
/// coroutine yields to the main chunk, and the scheduler's own loop finishes it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_coroutine_the_script_resumes_in_an_embedded_engine_yields_to_it_too() {
    let lua = lua();
    lua.load(
        r##"
        log = {}
        local function say(s) table.insert(log, s) end
        local waiting = coroutine.create(function() say("w1") task.wait(0.01) say("w2") end)
        local deferring = coroutine.create(function() say("d1") task.deferSelf() say("d2") end)
        say(tostring(select("#", coroutine.resume(waiting))))
        say(tostring(select("#", coroutine.resume(deferring))))
        task.defer(function() say("other") end)
        task.wait(0.05)
        say(coroutine.status(waiting) .. " " .. coroutine.status(deferring))
        "##,
    )
    .set_name("@main.luau")
    .exec_async()
    .await
    .expect("run");
    assert_eq!(log(&lua), ["w1", "1", "d1", "1", "d2", "other", "w2", "dead dead"]);
}

/// `spawn_task(f)`: a `@neoc/task` task (the scheduler's own), and a function that cancels it.
fn with_std_tasks(lua: &Lua) {
    let spawn_task = lua
        .create_function(|lua, body: mlua::Function| {
            let task = neoc_vm_core::scheduler::spawn(lua, body, mlua::MultiValue::new())?;
            lua.create_function(move |_, ()| Ok(task.cancel()))
        })
        .expect("spawn_task");
    lua.globals().set("spawn_task", spawn_task).expect("global");
}

/// A cancelled `@neoc/task` task never runs again, even when the script resumes its thread itself: its cancel closes
/// it at once, as Lute's `task.cancel` is `coroutine.close`, so `task.resume` refuses it as Lute refuses a dead
/// thread (it once ran on, and took what its wait got: a chunk of standard input meant for the next reader).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_task_resumed_by_the_script_does_not_run_on() {
    let lua = lua();
    with_std_tasks(&lua);
    run(
        &lua,
        r#"
        log = {}
        local th
        local cancel = spawn_task(function()
            th = coroutine.running()
            coroutine.yield()
            table.insert(log, "ran after its cancel")
        end)
        assert(cancel())
        table.insert(log, coroutine.status(th))
        local ok, err = pcall(task.resume, th)
        table.insert(log, tostring(ok) .. " " .. tostring(err))
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["dead", "false cannot resume thread with status dead"]);
}

/// Closing or cancelling many delayed threads takes each one's timers out without a walk over all the others (it
/// once scanned every timer for each close: 20,000 took many seconds), and the run then waits for none of them.
/// The bound is generous, for a debug build under load; the quadratic walk took far longer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_or_cancelling_many_delayed_threads_is_fast() {
    let lua = lua();
    let delay_task = lua
        .create_function(|lua, (secs, body): (f64, mlua::Function)| {
            let after = std::time::Duration::from_secs_f64(secs);
            let task = neoc_vm_core::scheduler::delay(lua, after, body, mlua::MultiValue::new())?;
            lua.create_function(move |_, ()| Ok(task.cancel()))
        })
        .expect("delay_task");
    lua.globals().set("delay_task", delay_task).expect("global");
    let started = std::sync::Arc::new(std::sync::Mutex::new(None::<std::time::Instant>));
    let mark = started.clone();
    let start = lua
        .create_function(move |_, ()| {
            *mark.lock().unwrap() = Some(std::time::Instant::now());
            Ok(())
        })
        .expect("start");
    lua.globals().set("start", start).expect("global");
    run(
        &lua,
        r#"
        local n = 20000
        local threads, cancels, deferred = table.create(n), table.create(n), table.create(n)
        for i = 1, n do
            threads[i] = task.delay(60, function() end)
            cancels[i] = delay_task(60, function() end)
            deferred[i] = task.defer(function() error("a closed thread ran") end)
        end
        start()
        for i = 1, n do
            coroutine.close(threads[i])
            assert(cancels[i]())
            coroutine.close(deferred[i])
        end
        "#,
    )
    .await
    .expect("run");
    let took = started.lock().unwrap().expect("started").elapsed();
    assert!(
        took < std::time::Duration::from_secs(10),
        "closing 20,000 delayed threads and tasks took {took:?}"
    );
    assert!(!lua.app_data_ref::<neoc_vm_core::scheduler::Scheduler>().expect("scheduler").had_task_errors());
}

/// Delays of the same deadline fire in the order they were made, those closed meanwhile left out. The clock stands
/// still while the script runs (tokio's paused clock, which moves only when every task waits), so the delays'
/// deadlines are the same instant, and only the order they were made in tells them apart: each delay samples the
/// clock itself, so on a running clock their deadlines differed and the tie was never tested.
#[tokio::test(start_paused = true)]
async fn equal_deadlines_fire_in_the_order_they_were_made_after_closes() {
    let lua = lua();
    let start = tokio::time::Instant::now();
    let now = lua.create_function(move |_, ()| Ok(start.elapsed().as_nanos())).expect("now");
    lua.globals().set("now", now).expect("global");
    run(
        &lua,
        r"
        log = {}
        local threads = {}
        for i = 1, 10 do
            threads[i] = task.delay(0.01, function() table.insert(log, tostring(i)) end)
        end
        -- the clock did not move while the delays were made
        assert(now() == 0)
        for i = 2, 10, 2 do
            coroutine.close(threads[i])
        end
        ",
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["1", "3", "5", "7", "9"]);
}

/// A `wait` where the script may not yield (a `table.sort` comparator) fails as Lute's does, and a script that
/// catches the error ends at once: the wait's timer once stayed until the collector freed the call, and the run
/// waited for it. (Lute v1.0.0 keeps its libuv timer: its loop stays alive for the whole wait, and the timer's resume
/// lands in the thread's next wait.) On a paused clock, which jumps to a timer when every task waits, so a timer
/// left behind shows as the time the run took.
#[tokio::test(start_paused = true)]
async fn a_wait_that_cannot_yield_leaves_no_timer_behind() {
    let lua = lua();
    let start = tokio::time::Instant::now();
    run(
        &lua,
        r#"
        local ok, err = pcall(table.sort, { 3, 1, 2 }, function(a, b)
            task.wait(60)
            return a < b
        end)
        assert(not ok and err == "attempt to yield across metamethod/C-call boundary", err)
        slept = task.wait(1)
        "#,
    )
    .await
    .expect("run");
    let took = start.elapsed();
    assert!(took < std::time::Duration::from_secs(2), "the run waited {took:?} for the refused wait");
    let slept: f64 = lua.load("return slept").eval().expect("slept");
    assert!((1.0..2.0).contains(&slept), "the next wait ended after {slept} s");
}

/// Wrong arguments are refused as Lute refuses them, as plain strings after the calling line; a thread that is
/// not suspended cannot be resumed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrong_arguments_are_refused_as_in_lute() {
    let lua = lua();
    run(
        &lua,
        r#"
        local function refused(f, ...)
            local ok, e = pcall(f, ...)
            assert(not ok)
            return e
        end
        errors = {
            refused(function() task.spawn() end),
            refused(function() task.defer(1) end),
            refused(function() task.resume(function() end) end),
            refused(function() task.delay("1", function() end) end),
            refused(function() task.delay(0, 1) end),
            refused(function() task.resume(coroutine.running()) end),
            refused(function() task.deferSelf(1) end),
        }
        "#,
    )
    .await
    .expect("run");
    let errors: Vec<String> = lua.load("return errors").eval().expect("errors");
    assert_eq!(
        errors,
        [
            "main.luau:8: task.spawn: Expected a thread or function as the first argument.",
            "main.luau:9: task.defer: Expected a thread or function as the first argument.",
            "main.luau:10: Expected a thread as the first argument.",
            "main.luau:11: invalid type string passed into task.delay",
            "main.luau:12: can only pass threads or functions to task.spawn",
            "main.luau:13: cannot resume thread with status running",
            "main.luau:14: task.deferSelf does not take any arguments",
        ]
    );
}

/// A thread that fails is reported and the others go on; the scheduler records it for the exit status.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failing_thread_is_reported_and_the_others_go_on() {
    let lua = lua();
    run(
        &lua,
        r#"
        log = {}
        task.spawn(function() error("first") end)
        task.defer(function() error("second") end)
        task.defer(function() table.insert(log, "still runs") end)
        "#,
    )
    .await
    .expect("run");
    assert_eq!(log(&lua), ["still runs"]);
    let failed =
        lua.app_data_ref::<neoc_vm_core::scheduler::Scheduler>().expect("scheduler").had_task_errors();
    assert!(failed);
}

/// What cannot be waited on, delayed or resumed is refused in Lute's words (checked against Lute v1.0.0).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused_in_lutes_words() {
    let lua = lua();
    run(
        &lua,
        r#"
        log = {}
        local function try(f, ...)
            local ok, e = pcall(f, ...)
            table.insert(log, tostring(ok) .. " " .. tostring(e))
        end
        local proxy = newproxy()
        try(task.delay, "soon", print)
        try(task.delay, proxy, print)
        try(task.wait, proxy)
        try(task.delay, 0, 42)
        local running
        running = coroutine.create(function() try(task.resume, running) end)
        coroutine.resume(running)
        local outer
        local inner = coroutine.create(function() try(task.resume, outer) end)
        outer = coroutine.create(function() coroutine.resume(inner) end)
        coroutine.resume(outer)
        "#,
    )
    .await
    .expect("run");
    assert_eq!(
        log(&lua),
        [
            "false invalid type string passed into task.delay",
            "false invalid argument #1 to 'delay' (duration expected, got userdata)",
            "false invalid argument #1 to 'wait' (duration expected, got userdata)",
            "false can only pass threads or functions to task.spawn",
            "false cannot resume thread with status running",
            "false cannot resume thread with status normal",
        ]
    );
}

/// `time.now()` is an `Instant`, not a `Duration`: `wait` and `delay` refuse it as Lute does, naming it by its
/// `__type` (`got instant`), and still take a `Duration`, whose length is how long `wait` waits (checked against
/// Lute v1.0.0).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_instant_is_refused_by_name_and_a_duration_is_waited_for() {
    let lua = lua();
    let time = neoc_vm_lute_time::open(&lua).expect("time");
    lua.globals().set("time", time).expect("global");
    run(
        &lua,
        r#"
        log = {}
        local function try(f, ...)
            local ok, e = pcall(f, ...)
            table.insert(log, tostring(ok) .. " " .. tostring(e))
        end
        try(task.wait, time.now())
        try(task.delay, time.now(), print)
        local waited = task.wait(time.duration.milliseconds(30))
        table.insert(log, tostring(waited >= 0.03))
        "#,
    )
    .await
    .expect("run");
    assert_eq!(
        log(&lua),
        [
            "false invalid argument #1 to 'wait' (duration expected, got instant)",
            "false invalid argument #1 to 'delay' (duration expected, got instant)",
            "true",
        ]
    );
}

/// A delay of nothing is refused naming what Luau calls a missing argument, `no value`; Luau names a light
/// userdata (which only the host makes) `userdata`, as it names a full one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_or_host_made_delay_is_named_as_luau_names_it() {
    let lua = lua();
    run(&lua, "local ok, e = pcall(task.delay) log = { e }").await.expect("run");
    assert_eq!(log(&lua), ["invalid type no value passed into task.delay"]);
    let light = mlua::Value::LightUserData(mlua::LightUserData(std::ptr::null_mut()));
    assert_eq!(super::type_name(Some(&light)), "userdata");
    assert_eq!(super::type_name(None), "no value");
}

/// A thread's status is named as `coroutine.status` names it.
#[test]
fn a_threads_status_is_named_as_coroutine_status_names_it() {
    let lua = Lua::new();
    let suspended = lua.create_thread(lua.load("coroutine.yield()").into_function().expect("f")).expect("t");
    suspended.resume::<()>(()).expect("yielded");
    assert_eq!(super::status_name(&suspended), "suspended");
    let dead = lua.create_thread(lua.load("return 1").into_function().expect("f")).expect("t");
    dead.resume::<()>(()).expect("ended");
    assert_eq!(super::status_name(&dead), "dead");
}

/// `deferSelf` in the main chunk of an engine its embedder drives (which the scheduler does not resume, so cannot
/// queue) gives way once instead of yielding to a scheduler that would never resume it: the chunk goes on, and the
/// engine's own loop runs what was queued.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn defer_self_in_the_main_chunk_of_an_embedded_engine_gives_way_and_goes_on() {
    let lua = lua();
    let chunk = lua.load(
        r#"
        log = {}
        task.defer(function() table.insert(log, "other") end)
        table.insert(log, "before")
        task.deferSelf()
        table.insert(log, "after")
        "#,
    );
    let chunk = chunk.set_name("@main.luau");
    let mut run = Box::pin(chunk.exec_async());
    // `deferSelf` gives way: the chunk is still pending after its first poll, with only what came before it done
    let first = std::future::poll_fn(|cx| std::task::Poll::Ready(run.as_mut().poll(cx))).await;
    assert!(first.is_pending(), "deferSelf returned at once");
    assert!(!log(&lua).contains(&"after".to_string()), "the chunk went on past deferSelf");
    run.await.expect("run");
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while log(&lua).len() < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the engine's loop ran the deferred thread");
    let mut log = log(&lua);
    assert_eq!(log.remove(0), "before");
    log.sort();
    assert_eq!(log, ["after", "other"]);
}

/// On a paused clock the time a wait or a delay takes is exact: a time is cut to whole milliseconds as Lute cuts it
/// (`0.0004` s is none, `0.0159` s is 15 ms), a `Duration` waits as long as the seconds it holds, and delays fire in
/// the order of their deadlines, whatever order they were made in.
#[tokio::test(start_paused = true)]
async fn waits_and_delays_take_exactly_the_whole_milliseconds_asked() {
    let lua = lua();
    let time = neoc_vm_lute_time::open(&lua).expect("time");
    lua.globals().set("time", time).expect("global");
    let start = tokio::time::Instant::now();
    #[allow(clippy::cast_precision_loss)]
    let now = lua.create_function(move |_, ()| Ok(start.elapsed().as_nanos() as f64 / 1e6)).expect("now");
    lua.globals().set("now", now).expect("global");
    run(
        &lua,
        r#"
        log = {}
        local function at(name) table.insert(log, name .. "@" .. now()) end
        task.delay(500, function() at("last") end)
        task.delay(0.5, function() at("last") end)
        task.delay(0.2, function() at("middle") end)
        task.delay(0.01, function() at("first") end)
        task.delay(time.duration.milliseconds(30), function() at("duration") end)
        task.delay(time.duration.seconds(1) - time.duration.milliseconds(900), function() at("derived") end)
        task.delay(0.0209, function() at("cut") end)
        table.insert(log, "short " .. task.wait(0.0004))
        table.insert(log, "cut " .. task.wait(0.0159))
        table.insert(log, "duration " .. task.wait(time.duration.milliseconds(40)))
        "#,
    )
    .await
    .expect("run");
    let log = log(&lua);
    // `delay(500)` is 500 s, so it is last of all; the others are in the order of their deadlines
    assert_eq!(
        log,
        [
            "short 0",
            "first@10",
            "cut 0.015",
            "cut@20",
            "duration@30",
            "duration 0.04",
            "derived@100",
            "middle@200",
            "last@500",
            "last@500000"
        ]
    );
}
