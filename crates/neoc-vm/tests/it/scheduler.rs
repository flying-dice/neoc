//! `@neoc/task` on the scheduler. [`install_task_functions`] spells it as the scripts here do.

use neoc_vm::mlua::{self, Lua, Value};
use neoc_vm::scheduler::Scheduler;

/// Globals `spawn`, `defer`, `delay` and `wait` (those of `@neoc/task`) and `await(task)` (`task:await()`).
fn install_task_functions(lua: &Lua) {
    let globals = lua.globals();
    let task = neoc_vm::modules::build(lua, "@neoc/task").expect("@neoc/task").unwrap();
    for name in ["spawn", "defer", "delay", "wait"] {
        globals.set(name, task.get::<Value>(name).unwrap()).unwrap();
    }
    let wait: Value = lua.load("return function(task) return task:await() end").eval().unwrap();
    globals.set("await", wait).unwrap();
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Runtime::new().unwrap()
}

fn engine() -> Lua {
    let lua = neoc_vm::make_engine().expect("engine");
    install_task_functions(&lua);
    lua
}

#[test]
fn wait_returns_elapsed() {
    rt().block_on(async {
        let e = engine();
        let elapsed: f64 =
            e.load("return await(spawn(function() return wait(0.05) end))").eval_async().await.expect("wait");
        assert!(elapsed >= 0.05, "elapsed={elapsed}");
        assert!(elapsed < 0.5, "elapsed={elapsed}");
    });
}

#[test]
fn spawn_returns_handle_and_runs() {
    rt().block_on(async {
        let e = engine();
        let (ran, kind): (bool, String) = e
            .load(
                r"
                local ran = false
                local h = spawn(function() ran = true end)
                await(h)
                return ran, type(h)
            ",
            )
            .eval_async()
            .await
            .expect("spawn_runs");
        assert!(ran);
        assert_eq!(kind, "userdata");
    });
}

/// From neoc's Luau suite: the first slice runs before `spawn` returns, arguments arrive with their holes, and
/// the first value a task returns reaches whoever awaits it, each time.
#[test]
fn spawn_runs_its_first_slice_at_once_and_passes_arguments_and_results() {
    rt().block_on(async {
        let e = engine();
        let ok: bool = e
            .load(
                r##"
                local order = {}
                local h = spawn(function() table.insert(order, "spawned") end)
                table.insert(order, "caller")
                await(h)
                assert(order[1] == "spawned" and order[2] == "caller")

                assert(await(spawn(function(...) return select("#", ...) end)) == 0)
                local got = await(spawn(function(...) return { n = select("#", ...), ... } end, 1, nil, 3))
                assert(got[1] == 1 and got[2] == nil and got[3] == 3 and got.n == 3)
                assert(await(defer(function(x, y) return x .. y end, "x", "y")) == "xy")
                assert(await(delay(0, function(x) return x end, 42)) == 42)

                local done = spawn(function() return "done" end)
                assert(await(done) == "done" and await(done) == "done" and done:is_finished())
                assert(done:cancel() == false)
                -- the first value only, and no error beside it
                local one, two, three = await(spawn(function() return 1, 2, 3 end))
                assert(one == 1 and two == nil and three == nil)
                local none, err = await(spawn(function() end))
                assert(none == nil and err == nil)

                -- a table a task returns is the table itself, not a copy
                local t = {}
                assert(await(spawn(function() wait(0) return t end)) == t)
                return true
            "##,
            )
            .eval_async()
            .await
            .expect("spawn");
        assert!(ok);
    });
}

#[test]
fn deferred_and_delayed_tasks_run_after_the_batch_in_order() {
    rt().block_on(async {
        let e = engine();
        let order: Vec<String> = e
            .load(
                r#"
                local order = {}
                local d = defer(function() table.insert(order, "deferred") end)
                table.insert(order, "immediate")
                await(d)
                local h1 = defer(function() table.insert(order, "1") end)
                local h2 = defer(function() table.insert(order, "2") end)
                local h3 = defer(function() table.insert(order, "3") end)
                await(h1) await(h2) await(h3)
                local late = delay(0, function() table.insert(order, "delayed") end)
                table.insert(order, "before")
                await(late)
                return order
            "#,
            )
            .eval_async()
            .await
            .expect("defer");
        assert_eq!(order, ["immediate", "deferred", "1", "2", "3", "before", "delayed"]);
    });
}

#[test]
fn many_concurrent_tasks_all_finish() {
    rt().block_on(async {
        let e = engine();
        let count: i64 = e
            .load(
                r"
                local count, handles = 0, {}
                for i = 1, 100 do
                    handles[i] = spawn(function() wait(i % 2 == 0 and 0 or 0.01) count = count + 1 end)
                end
                for _, h in ipairs(handles) do await(h) end
                return count
            ",
            )
            .eval_async()
            .await
            .expect("stress");
        assert_eq!(count, 100);
    });
}

#[test]
fn what_cannot_run_is_refused() {
    rt().block_on(async {
        let e = engine();
        let number: String = e
            .load(
                r#"
                local _, number = pcall(defer, 42)
                -- a coroutine is not a function
                local _, thread = pcall(spawn, coroutine.create(function() end))
                assert(tostring(thread):find("@neoc/task.spawn: argument #1 'body': expected a function", 1, true))
                return tostring(number)
            "#,
            )
            .eval_async()
            .await
            .expect("refusals");
        assert!(number.contains("@neoc/task.defer: argument #1 'body': expected a function"), "{number}");
    });
}

#[test]
fn cancel_prevents_delayed_execution() {
    rt().block_on(async {
        let e = engine();
        let (ran, first, second): (bool, bool, bool) = e
            .load(
                r"
                local ran = false
                local dh
                local h = spawn(function()
                    dh = delay(0.2, function() ran = true end)
                    local first = dh:cancel()
                    wait(0.05)
                    return first
                end)
                local first = await(h)
                return ran, first, dh:cancel()
            ",
            )
            .eval_async()
            .await
            .expect("cancel_delay");
        assert!(!ran, "delayed task should have been cancelled");
        assert!(first && !second, "only the first cancel is the one that cancelled");
    });
}

/// A delayed or deferred task whose time came while the script was still running, and which the script then
/// cancelled in the same breath, never runs. The pause gives the task's time to come: it is then blocked on the
/// VM's lock, where an abort does not reach it.
#[test]
fn a_task_cancelled_after_its_time_came_but_before_the_script_waited_never_runs() {
    rt().block_on(async {
        let e = engine();
        let pause = e.create_function(|_, ()| {
            std::thread::sleep(std::time::Duration::from_millis(30));
            Ok(())
        });
        e.globals().set("pause", pause.unwrap()).unwrap();
        let (ran, kinds): (Vec<String>, Vec<String>) = e
            .load(
                r#"
                local ran = {}
                local delayed = delay(0, function() table.insert(ran, "delayed") end)
                local later = delay(0.01, function() table.insert(ran, "later") end)
                local deferred = defer(function() table.insert(ran, "deferred") end)
                pause()
                assert(delayed:cancel() and later:cancel() and deferred:cancel())
                wait(0.05)
                local kinds = {}
                for _, t in { delayed, later, deferred } do
                    table.insert(kinds, select(2, await(t)).kind)
                end
                return ran, kinds
            "#,
            )
            .eval_async()
            .await
            .expect("cancelled");
        assert!(ran.is_empty(), "cancelled tasks ran: {ran:?}");
        assert_eq!(kinds, ["cancelled", "cancelled", "cancelled"]);
    });
}

#[test]
fn await_cancelled_returns_nil_cancelled() {
    rt().block_on(async {
        let e = engine();
        let (is_nil, err, finished): (bool, String, bool) = e
            .load(
                r"
                local h = delay(1, function() end)
                local before = h:is_finished()
                h:cancel()
                local r, e = await(h)
                return r == nil, e.kind, not before and h:is_finished()
            ",
            )
            .eval_async()
            .await
            .expect("await_cancelled");
        assert!(is_nil);
        assert_eq!(err, "cancelled");
        assert!(finished, "a cancelled task is finished, a pending one is not");
    });
}

#[test]
fn wait_all_does_not_deadlock_on_unawaited_async_tasks() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        rt().block_on(async {
            let e = engine();
            e.load("spawn(function() wait(0.01) end)").exec_async().await.expect("exec");

            let scheduler = e.app_data_ref::<Scheduler>().unwrap();
            scheduler.wait_all();
        });
        tx.send(()).ok();
    });
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .expect("wait_all deadlocked — did not complete within 10s");
}

#[test]
fn unawaited_error_sets_had_task_errors() {
    rt().block_on(async {
        let e = engine();
        e.load(r#"spawn(function() error("unhandled") end)"#).exec_async().await.expect("exec");

        let scheduler = e.app_data_ref::<Scheduler>().unwrap();
        scheduler.wait_all();
        assert!(scheduler.had_task_errors(), "should flag un-awaited errors");
    });
}

#[test]
fn awaited_error_does_not_set_had_task_errors() {
    rt().block_on(async {
        let e = engine();
        e.load(r#"await(spawn(function() error("handled") end))"#).exec_async().await.expect("exec");

        let scheduler = e.app_data_ref::<Scheduler>().unwrap();
        scheduler.wait_all();
        assert!(!scheduler.had_task_errors(), "awaited errors should not flag");
    });
}

#[test]
fn defer_cancel_before_execution() {
    rt().block_on(async {
        let e = engine();
        let (ran, err): (bool, String) = e
            .load(
                r"
                local ran = false
                local dh
                local h = spawn(function()
                    dh = defer(function() ran = true end)
                    dh:cancel()
                    wait(0.05)
                    return ran
                end)
                return await(h), select(2, await(dh)).kind
            ",
            )
            .eval_async()
            .await
            .expect("defer_cancel");
        assert!(!ran, "deferred task should have been cancelled");
        assert_eq!(err, "cancelled");
    });
}

/// A script that was shut down starts nothing: a task is cancelled before its first slice.
#[test]
fn a_shut_down_script_starts_no_task() {
    rt().block_on(async {
        let life = neoc_vm::Life::new();
        let e = neoc_vm::make_engine_in(life.clone()).expect("engine");
        install_task_functions(&e);
        life.shutdown();
        let (ran, err): (bool, String) = e
            .load(
                r"
                local ran = false
                local h = spawn(function() ran = true end)
                return ran, select(2, await(h)).kind
            ",
            )
            .eval_async()
            .await
            .expect("the script");
        assert!(!ran);
        assert_eq!(err, "cancelled");
    });
}

/// Shutting the script down aborts a task that is waiting.
#[test]
fn a_shutdown_aborts_a_waiting_task() {
    rt().block_on(async {
        let life = neoc_vm::Life::new();
        let e = neoc_vm::make_engine_in(life.clone()).expect("engine");
        install_task_functions(&e);
        e.load("reached = false spawn(function() wait(0.2) reached = true end)")
            .exec_async()
            .await
            .expect("the script");
        life.shutdown();
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        assert!(!e.globals().get::<bool>("reached").unwrap());
    });
}

/// An engine with a global `explode()`: a host function that panics.
fn engine_with_a_panicking_function() -> Lua {
    let e = engine();
    let explode = e.create_function(|_, ()| -> mlua::Result<()> { panic!("the module broke") }).unwrap();
    e.globals().set("explode", explode).unwrap();
    e
}

#[test]
fn a_host_function_that_panics_fails_its_task_in_any_slice() {
    rt().block_on(async {
        let e = engine_with_a_panicking_function();
        let run = e
            .load(
                r#"
                local first = spawn(function() explode() end)
                local later = spawn(function() wait(0) explode() end)
                local delayed = delay(0, function() explode() end)
                local r1, e1 = await(first)
                local r2, e2 = await(later)
                local r3, e3 = await(delayed)
                local after = spawn(function() wait(0) return "still runs" end)
                assert(e1.kind == "failed" and tostring(e1) == "@neoc/task.Task:await: failed: " .. e1.reason)
                return r1 == nil and r2 == nil and r3 == nil, e1.reason, e2.reason, e3.reason, (await(after))
            "#,
            )
            .eval_async::<(bool, String, String, String, String)>();
        // before the fix a panic after the first slice never completed its handle: `await` waited for ever
        let (nil, e1, e2, e3, after) = tokio::time::timeout(std::time::Duration::from_secs(10), run)
            .await
            .expect("an await of a task that panicked returned")
            .expect("the script ran");
        assert!(nil, "a task that panicked returns no value");
        for err in [e1, e2, e3] {
            assert!(err.contains("a host function panicked: the module broke"), "{err}");
        }
        assert_eq!(after, "still runs");
    });
}

#[test]
fn error_in_spawned_task_isolated() {
    rt().block_on(async {
        let e = engine();
        let (h1_nil, h1_err_contains, h2_ok): (bool, bool, String) = e
            .load(
                r#"
                local h1 = spawn(function() error("boom") end)
                local h2 = spawn(function() return "ok" end)
                local r1, err1 = await(h1)
                local r2 = await(h2)
                return r1 == nil, tostring(err1):find("boom") ~= nil, r2
            "#,
            )
            .eval_async()
            .await
            .expect("isolated");
        assert!(h1_nil);
        assert!(h1_err_contains);
        assert_eq!(h2_ok, "ok");
    });
}

/// A module required by path runs on globals of its own, and so do the tasks it spawns: a task reads the module's
/// global, not the script's, and the script never sees the module's.
#[test]
fn a_modules_tasks_keep_its_globals() {
    rt().block_on(async {
        let source = neoc_vm::resolve::MemorySource::new([(
            "m.luau".to_owned(),
            br#"
            local task = require("@neoc/task")
            secret = "module"
            return {
                read = function()
                    return task.spawn(function() task.wait(0.01) return secret end):await()
                end,
            }
            "#
            .to_vec(),
        )]);
        let config = neoc_vm::PackageConfig::default().reading(std::sync::Arc::new(source));
        let e = neoc_vm::package::make_engine(neoc_vm::Life::new(), &config).expect("engine");
        let (read, seen): (String, String) = e
            .load(r#"secret = "script" local m = require("./m") return m.read(), secret"#)
            .set_name("main.luau")
            .eval_async()
            .await
            .expect("script");
        assert_eq!((read.as_str(), seen.as_str()), ("module", "script"));
    });
}

/// Deferred tasks take turns at their waits, as Lute's deferred threads do: one that waits lets the next one run
/// (they once ran one after another, each after the one before it had ended).
#[test]
fn deferred_tasks_take_turns_at_their_waits() {
    rt().block_on(async {
        let e = engine();
        let order: Vec<String> = e
            .load(
                r#"
                local order = {}
                local a = defer(function() table.insert(order, "a1") wait(0) table.insert(order, "a2") end)
                local b = defer(function() table.insert(order, "b1") wait(0) table.insert(order, "b2") end)
                await(a) await(b)
                return order
            "#,
            )
            .eval_async()
            .await
            .expect("defer");
        assert_eq!(order, ["a1", "b1", "a2", "b2"]);
    });
}

/// The same order when the clock has already reached the tick a wait of no time rounds up to by the time the wait is
/// first polled. A paused clock stands exactly on a tick, the case a running clock reaches only when the wait is
/// preempted across a millisecond boundary while another thread turns tokio's timer wheel (CI run 47756607484): a wait
/// on tokio's own timer then ended in its first poll, without yielding, and `a` ran on to "a2" before `b` started.
#[test]
fn a_wait_of_no_time_yields_even_when_its_deadline_has_passed_at_its_first_poll() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
    rt.block_on(async {
        let e = engine();
        let order: Vec<String> = e
            .load(
                r#"
                local order = {}
                local a = defer(function() table.insert(order, "a1") wait(0) table.insert(order, "a2") end)
                local b = defer(function() table.insert(order, "b1") wait(0) table.insert(order, "b2") end)
                await(a) await(b)
                return order
            "#,
            )
            .eval_async()
            .await
            .expect("defer");
        assert_eq!(order, ["a1", "b1", "a2", "b2"]);
    });
}

/// A handler the embedder drives itself (`call_async`, as `NeoCloud` calls one) that defers two tasks and waits for no
/// time goes on only once both have had their first turn, as in Lute, where the handler's thread waits on the one
/// scheduler too. Its wait once woke the embedder as soon as its timer fired, so the handler could run on while the
/// second task was still queued. On both runtimes `NeoCloud` may use.
#[test]
fn a_handlers_wait_of_no_time_ends_behind_the_tasks_it_deferred() {
    let current = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    for rt in [current, rt()] {
        rt.block_on(async {
            let e = engine();
            let handler: mlua::Function = e
                .load(
                    r#"
                    return function()
                        local order = {}
                        local a = defer(function() table.insert(order, "a1") wait(0) table.insert(order, "a2") end)
                        local b = defer(function() table.insert(order, "b1") wait(0) table.insert(order, "b2") end)
                        wait(0)
                        table.insert(order, "handler")
                        await(a) await(b)
                        return order
                    end
                "#,
                )
                .eval()
                .expect("handler");
            let order: Vec<String> = handler.call_async(()).await.expect("handler");
            let at = |entry: &str| order.iter().position(|logged| logged == entry).expect(entry);
            assert!(at("a1") < at("handler") && at("b1") < at("handler"), "{order:?}");
            assert_eq!(order.len(), 5, "{order:?}");
        });
    }
}

/// A `wait` where the script may not yield (a `table.sort` comparator) fails as Lute's does, and a script that
/// catches the error ends at once: the wait's timer once stayed until the collector freed the call, and the run
/// waited the whole time for it. On a paused clock, which jumps to a timer when every task waits.
#[test]
fn a_wait_that_cannot_yield_does_not_hold_the_run() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
    rt.block_on(async {
        let e = engine();
        let main = e
            .load(
                r#"
                local ok, err = pcall(table.sort, { 3, 1, 2 }, function(a, b)
                    wait(60)
                    return a < b
                end)
                assert(not ok and string.find(err, "attempt to yield across", 1, true), err)
                "#,
            )
            .into_function()
            .unwrap();
        let start = tokio::time::Instant::now();
        Scheduler::run(&e, main).await.expect("run");
        let took = start.elapsed();
        assert!(took < std::time::Duration::from_secs(1), "the run waited {took:?} for the refused wait");
    });
}

/// An embedder that ran its script with `Scheduler::run` and calls a function of it afterwards (`call_async`) gets
/// its waits driven: the run once left the engine marked as driven when it ended, so no loop fired the timer.
#[test]
fn a_wait_in_a_call_after_the_run_ended_ends() {
    rt().block_on(async {
        let e = engine();
        let main = e.load("function later() return wait(0.01) end").into_function().unwrap();
        Scheduler::run(&e, main).await.expect("run");
        let later: mlua::Function = e.globals().get("later").unwrap();
        let slept: f64 = tokio::time::timeout(std::time::Duration::from_secs(10), later.call_async(()))
            .await
            .expect("the wait after the run ended")
            .expect("later");
        assert!(slept >= 0.01, "slept {slept}");
    });
}

/// One tokio runtime per VM: an embedder that started the engine's loop with `defer` on one current-thread runtime,
/// finished that `block_on` and keeps the runtime alive but idle, then calls `wait` on the same VM from a second
/// runtime gets an error at once, not a wait that never ends; once the first runtime is dropped, the second drives the
/// VM.
#[test]
fn a_wait_from_a_second_runtime_is_refused_while_the_first_owns_the_vm() {
    let current = || tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let e = engine();
    let first = current();
    first.block_on(async {
        e.load("order = {} defer(function() table.insert(order, 'deferred') end)")
            .exec_async()
            .await
            .expect("defer");
    });
    let later: mlua::Function = e.load("return function() return wait(0.01) end").eval().unwrap();
    let second = current();
    let call = || {
        second.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(10), later.call_async::<f64>(())).await
        })
    };
    let error = call().expect("refused at once").expect_err("a second runtime drove the VM");
    assert!(error.to_string().contains("this VM is driven by another tokio runtime"), "{error}");
    drop(first);
    let slept =
        call().expect("the wait ended").expect("the second runtime drives the VM once the first is gone");
    assert!(slept >= 0.01, "slept {slept}");
    let order: Vec<String> = e.load("return order").eval().unwrap();
    assert_eq!(order, ["deferred"]);
}

/// A task whose thread the script closes ends as cancelled, and whoever awaits it goes on.
#[test]
fn a_task_whose_thread_is_closed_ends_as_cancelled() {
    rt().block_on(async {
        let e = engine();
        let run = e
            .load(
                r"
                local thread
                local t = spawn(function() thread = coroutine.running() wait(60) end)
                assert(coroutine.close(thread))
                local value, err = await(t)
                return value == nil and err.kind, t:is_finished()
            ",
            )
            .eval_async::<(String, bool)>();
        let (kind, finished) = tokio::time::timeout(std::time::Duration::from_secs(10), run)
            .await
            .expect("the await of a closed task returned")
            .expect("the script ran");
        assert_eq!((kind.as_str(), finished), ("cancelled", true));
    });
}

/// A task whose next turn is queued (it yielded by itself), that the script then resumes itself into a wait and closes,
/// ends as cancelled, and whoever awaits it goes on. Its wait was once recorded as a thread of `@lute/task`'s rather
/// than as the task's, and closing it left the task running for ever. Cancelling such a task closes its thread.
#[test]
fn a_task_closed_or_cancelled_after_its_next_turn_was_queued_still_ends() {
    let log = run_logged(
        r#"
        log = {}
        local function waiting_task()
            local th
            local t = spawn(function()
                th = coroutine.running()
                coroutine.yield() -- its next turn is queued
                wait(60)
            end)
            coroutine.resume(th) -- before its turn: it waits, yielding to the script
            return t, th
        end
        local closed, th = waiting_task()
        coroutine.close(th)
        local _, err = await(closed)
        table.insert(log, "closed " .. err.kind)
        local cancelled, th2 = waiting_task()
        cancelled:cancel()
        local _, err2 = await(cancelled)
        table.insert(log, "cancelled " .. err2.kind)
        wait(0) -- the scheduler's next turn lets the thread go
        table.insert(log, coroutine.status(th2))
        "#,
        10,
    );
    assert_eq!(log, ["closed cancelled", "cancelled cancelled", "dead"]);
}

/// `Scheduler::run` (what `neoc run` does) lasts until no work is left: a task still waiting when the main chunk
/// returns is waited for, not cancelled. On a paused clock: a timer's deadline counts from the call that set it, so on
/// a running clock a main chunk held up for more than 10 ms between the `delay` and the `wait` rightly fired the delay
/// first (seen under load).
#[test]
fn a_run_waits_for_the_tasks_the_script_left() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
    rt.block_on(async {
        let e = engine();
        let main = e
            .load(
                r#"
                done = {}
                delay(0.02, function() table.insert(done, "delayed") end)
                spawn(function() wait(0.01) table.insert(done, "waited") end)
                table.insert(done, "main")
            "#,
            )
            .into_function()
            .expect("chunk");
        Scheduler::run(&e, main).await.expect("run");
        let done: Vec<String> = e.load("return done").eval().expect("done");
        assert_eq!(done, ["main", "waited", "delayed"]);
    });
}

/// A task that yields by itself (`coroutine.yield`) goes on in its next turn, as it always has.
#[test]
fn a_task_that_yields_by_itself_goes_on() {
    rt().block_on(async {
        let e = engine();
        let order: Vec<String> = e
            .load(
                r#"
                local order = {}
                local t = spawn(function()
                    table.insert(order, "t1")
                    coroutine.yield()
                    table.insert(order, "t2")
                    return "done"
                end)
                table.insert(order, "main")
                table.insert(order, (await(t)))
                return order
            "#,
            )
            .eval_async()
            .await
            .expect("yield");
        assert_eq!(order, ["t1", "main", "t2", "done"]);
    });
}

/// Run `source` as `neoc run` does, within `secs` (fails if the run does not end by then); the script's `log`.
fn run_logged(source: &str, secs: u64) -> Vec<String> {
    run_logged_with(source, secs, |_| {})
}

/// [`run_logged`], with `setup` given the engine before the script runs.
fn run_logged_with(source: &str, secs: u64, setup: impl FnOnce(&Lua)) -> Vec<String> {
    rt().block_on(async {
        let e = engine();
        setup(&e);
        let main = e.load(source).set_name("@main.luau").into_function().expect("chunk");
        tokio::time::timeout(std::time::Duration::from_secs(secs), Scheduler::run(&e, main))
            .await
            .expect("the run ended")
            .expect("run");
        e.load("return log").eval().expect("log")
    })
}

/// A task waiting in `wait` that the script resumes itself (`coroutine.resume`) yields back to it and keeps its
/// wake-up: it finishes, as a task, and the run ends (it once waited for ever).
#[test]
fn a_waiting_task_the_script_resumes_itself_still_wakes_and_finishes() {
    let log = run_logged(
        r#"
        log = {}
        local th
        local t = spawn(function() th = coroutine.running() wait(0.05) table.insert(log, "task done") return 7 end)
        table.insert(log, tostring(coroutine.resume(th)))
        table.insert(log, tostring(await(t)))
        "#,
        10,
    );
    assert_eq!(log, ["true", "task done", "7"]);
}

/// An `@neoc/*` call that waits inside a coroutine the script resumes itself yields the coroutine (with no values) to
/// whoever resumed it, as an `@lute/*` call does, and the scheduler finishes the coroutine; it once handed the
/// coroutine's resumer mlua's internal pending value and never resumed it.
#[test]
fn a_std_wait_in_a_coroutine_the_script_resumes_yields_to_it() {
    let log = run_logged(
        r##"
        log = {}
        local co = coroutine.wrap(function()
            table.insert(log, "co start")
            wait(0.01)
            table.insert(log, "co after wait")
            return "r"
        end)
        table.insert(log, "co returned " .. select("#", co()))
        local t = spawn(function()
            local c2 = coroutine.wrap(function() wait(0.01) table.insert(log, "inner after wait") return "inner" end)
            table.insert(log, "inner returned " .. select("#", c2()))
        end)
        await(t)
        wait(0.05)
        table.insert(log, "end")
        "##,
        10,
    );
    assert_eq!(
        log,
        ["co start", "co returned 0", "inner returned 0", "co after wait", "inner after wait", "end"]
    );
}

/// A server of one event stream (`text/event-stream`) on a loopback port, for one connection: the connection gets its
/// headers at once, then `data: n1` only when the test releases it (a message on the returned sender), and is held
/// open, sending nothing more, until the client goes away. Its base URL and the release.
fn event_stream_server() -> (String, std::sync::mpsc::Sender<()>) {
    use std::io::{Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (release, released) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let Ok((mut connection, _)) = listener.accept() else { return };
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\r\n\r\n") && connection.read(&mut byte).is_ok_and(|n| n == 1) {
            request.push(byte[0]);
        }
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\n\r\n";
        if connection.write_all(head.as_bytes()).is_err() {
            return;
        }
        if released.recv_timeout(std::time::Duration::from_secs(10)).is_err() {
            return;
        }
        if connection.write_all(b"data: n1\n\n").is_err() {
            return;
        }
        while connection.read(&mut byte).is_ok_and(|n| n > 0) {}
    });
    (format!("http://127.0.0.1:{port}/"), release)
}

/// Registers `release()` in the engine: the script calls it to have the server send its first event.
fn with_release(release: std::sync::mpsc::Sender<()>) -> impl FnOnce(&Lua) {
    move |lua| {
        let release = lua
            .create_function(move |_, ()| {
                release.send(()).ok();
                Ok(())
            })
            .unwrap();
        lua.globals().set("release", release).unwrap();
    }
}

/// A stream read (an mlua-ir `Stream`'s `next`) that waits inside a coroutine the script resumes itself yields the
/// coroutine (with no values) to whoever resumed it, as an `@neoc/*` wait does, and the scheduler finishes the coroutine.
/// The read was once made by mlua rather than by the host: it handed the resumer mlua's internal pending value and
/// never finished. The event is released only once `coroutine.resume` has returned, so the read always waits.
#[test]
fn a_stream_read_in_a_coroutine_the_script_resumes_yields_to_it_and_finishes() {
    let (base, release) = event_stream_server();
    let log = run_logged_with(
        &format!(
            r##"
            log = {{}}
            local http = require("@neoc/http")
            local events = assert(http.events("{base}"))
            local co = coroutine.create(function()
                local event, err = events:next()
                table.insert(log, "read " .. tostring(event and event.data) .. " " .. tostring(err))
            end)
            table.insert(log, "resume gave " .. select("#", coroutine.resume(co)))
            release()
            for _ = 1, 500 do -- until the coroutine finishes, for at most about 5 s
                if coroutine.status(co) == "dead" then break end
                wait(0.01)
            end
            table.insert(log, coroutine.status(co))
            events:close()
            "##
        ),
        10,
        with_release(release),
    );
    assert_eq!(log, ["resume gave 1", "read n1 nil", "dead"]);
}

/// A task cancelled while it waits in a stream read lets go of the read in the scheduler's next turn, as of any host
/// call: the stream is free for the next reader, which gets the next event. The read was once made by mlua rather
/// than by the host, and kept until the cancelled thread was collected ("the stream is already being read"). `spawn`
/// runs the reader into its read before it returns, and the event is released only after the cancel, so the
/// cancelled task never has it to read.
#[test]
fn a_task_cancelled_in_a_stream_read_lets_go_of_the_stream_at_once() {
    let (base, release) = event_stream_server();
    let log = run_logged_with(
        &format!(
            r#"
            log = {{}}
            local http = require("@neoc/http")
            local events = assert(http.events("{base}"))
            local reader = spawn(function() events:next() table.insert(log, "the cancelled task read") end)
            reader:cancel()
            wait(0) -- the scheduler's next turn, where it lets go of the cancelled task's thread
            release()
            local ok, event, err = pcall(function() return events:next() end)
            table.insert(log, tostring(ok) .. " " .. tostring(ok and event and event.data or event) .. " " .. tostring(err))
            events:close()
            "#
        ),
        10,
        with_release(release),
    );
    assert_eq!(log, ["true n1 nil"]);
}

/// A delayed task that is cancelled takes its timer out of the scheduler's queue at once: a script that replaces a
/// delayed task over and over (a debounce) holds no timer for the ones it cancelled, and the run does not wait for
/// their deadlines.
#[test]
fn a_cancelled_delay_takes_its_timer_out() {
    let started = std::time::Instant::now();
    let log = run_logged(
        r#"
        log = {}
        local pending
        for i = 1, 2000 do
            if pending then pending:cancel() end
            pending = delay(30, function() end)
        end
        pending:cancel()
        table.insert(log, "replaced")
        "#,
        10,
    );
    assert_eq!(log, ["replaced"]);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

/// A task resumes in the tracing span it was started in, each time (`@neoc/tracing`'s `Span:in_scope` promise): a call
/// it makes after a wait is a child of the span that was current when it was spawned (NEOC-521, NEOC-522).
#[test]
fn a_task_resumes_in_the_span_it_was_started_in() {
    use std::sync::{Arc, Mutex};
    use tracing_core::span::{Attributes, Current, Id, Record};
    use tracing_core::{Event, Metadata, Subscriber};

    /// A span's name and its parent's.
    type Made = (String, Option<String>);

    /// Each span made, with its parent; the spans entered, per thread.
    #[derive(Default)]
    struct Parents {
        made: Mutex<Vec<(&'static Metadata<'static>, Option<u64>)>>,
        stack: Mutex<Vec<u64>>,
        seen: Arc<Mutex<Vec<Made>>>,
    }
    impl Subscriber for Parents {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            metadata.target() != "neoc_bridge"
        }
        fn new_span(&self, span: &Attributes<'_>) -> Id {
            let parent = span.parent().map(Id::into_u64).or_else(|| {
                span.is_contextual().then(|| self.stack.lock().unwrap().last().copied()).flatten()
            });
            let mut made = self.made.lock().unwrap();
            made.push((span.metadata(), parent));
            let parent_name = parent.map(|id| made[usize::try_from(id - 1).unwrap()].0.name().to_owned());
            self.seen.lock().unwrap().push((span.metadata().name().to_owned(), parent_name));
            Id::from_u64(made.len() as u64)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, _: &Event<'_>) {}
        fn enter(&self, span: &Id) {
            self.stack.lock().unwrap().push(span.into_u64());
        }
        fn exit(&self, _: &Id) {
            self.stack.lock().unwrap().pop();
        }
        fn current_span(&self) -> Current {
            match self.stack.lock().unwrap().last() {
                Some(id) => {
                    let metadata = self.made.lock().unwrap()[usize::try_from(id - 1).unwrap()].0;
                    Current::new(Id::from_u64(*id), metadata)
                }
                None => Current::none(),
            }
        }
    }

    let parents = Parents::default();
    let seen = parents.seen.clone();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
    tracing::subscriber::with_default(parents, || {
        runtime.block_on(async {
            let e = engine();
            let start: mlua::Function = e
                .load(
                    r#"
                    local time = require("@neoc/time")
                    return function()
                        return spawn(function()
                            wait(0.01)
                            time.sleep(time.Duration.from_millis(1))
                        end)
                    end
                    "#,
                )
                .eval()
                .unwrap();
            let request = tracing::info_span!("request");
            let task: Value = request.in_scope(|| start.call(())).unwrap();
            e.globals().set("t", task).unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(10), e.load("await(t)").exec_async())
                .await
                .expect("the task ended")
                .unwrap();
        });
    });
    let seen = seen.lock().unwrap().clone();
    // the task was admitted inside the call that spawned it, itself in `request`
    let parent =
        |name: &str| seen.iter().find(|(made, _)| made == name).and_then(|(_, parent)| parent.clone());
    assert_eq!(parent("time.sleep").as_deref(), Some("task.spawn"), "{seen:?}");
    assert_eq!(parent("task.spawn").as_deref(), Some("request"), "{seen:?}");
}

/// What a host call that never ends (it wakes itself at every poll) says when its future is dropped.
struct Dropped(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// An engine with `spin()`, a host call that wakes itself at every poll and never ends, and `dropped()`, whether a
/// `spin` call's future has been let go of.
fn spinning_engine() -> Lua {
    let e = engine();
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let held = flag.clone();
    let spin = neoc_vm::lifecycle::async_function(&e, neoc_vm::lifecycle::Role::Wait, move |_, ()| {
        let guard = Dropped(held.clone());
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
    e.globals().set("spin", spin).expect("global");
    let dropped =
        e.create_function(move |_, ()| Ok(flag.load(std::sync::atomic::Ordering::SeqCst))).expect("dropped");
    e.globals().set("dropped", dropped).expect("global");
    e
}

/// A thread a wake put in the queue still waits in its call (a wake says the call can be polled again, not that it
/// has ended): closing the thread or cancelling its task before its turn lets go of the call at once.
#[test]
fn a_thread_a_wake_queued_lets_go_of_its_call_when_closed_or_cancelled_before_its_turn() {
    for (how, script) in [
        (
            "closed",
            r"
            log = {}
            local th
            spawn(function() th = coroutine.running() spin() end)
            -- runs after the wake has queued `th`, before `th`'s turn
            defer(function() coroutine.close(th) table.insert(log, tostring(dropped())) end)
            wait(0.05)
            ",
        ),
        (
            "cancelled",
            r"
            log = {}
            local t = spawn(function() spin() end)
            t:cancel()
            wait(0.05)
            table.insert(log, tostring(dropped()))
            ",
        ),
    ] {
        rt().block_on(async {
            let e = spinning_engine();
            let main = e.load(script).set_name("@main.luau").into_function().expect("chunk");
            tokio::time::timeout(std::time::Duration::from_secs(10), Scheduler::run(&e, main))
                .await
                .expect("the run ended")
                .expect("run");
            let log: Vec<String> = e.load("return log").eval().expect("log");
            assert_eq!(log, ["true"], "the call of a thread {how} before its turn was kept");
        });
    }
}

/// Story 024: a failed task said on stderr when it failed counts for the exit status, though the script awaits the
/// task later (after the turn it failed in).
#[test]
fn a_failure_said_before_the_script_awaits_its_task_still_counts() {
    rt().block_on(async {
        let e = engine();
        let main = e
            .load(r#"local t = spawn(function() error("the feed went away") end) wait(0.05) pcall(await, t)"#)
            .set_name("@main.luau")
            .into_function()
            .expect("chunk");
        Scheduler::run(&e, main).await.expect("run");
        let scheduler = e.app_data_ref::<Scheduler>().expect("scheduler");
        scheduler.wait_all();
        assert!(scheduler.had_task_errors(), "a failure said did not count");
    });
}
