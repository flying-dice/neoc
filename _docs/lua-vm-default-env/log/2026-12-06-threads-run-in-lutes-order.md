# 2026-12-06 · Threads run in Lute's order, and a run waits for them

neoc's scheduler now runs threads the way Lute's run loop does (`lute/runtime/src/runtime.cpp`, pinned at v1.0.0), on tokio. There is one queue of threads that are ready to run. `task.defer` puts a thread at its back; `task.spawn` runs it inside the call until it first waits. Each turn fires the timers that are due, takes in whatever finished meanwhile (a file read, a child process), queues the threads that were waiting for it, and then resumes one thread from the front. `coroutine.close` is back, and a run lasts until no work is left. This supersedes the [2026-12-06 entry on the built-ins](2026-12-06-lutes-built-ins-read-only.md) on `coroutine.close`.

```sh
neoc run --allow @lute/task -e '
local task = require("@lute/task")
task.delay(0.05, function() print("delayed") end)
task.defer(function() print("deferred") end)
task.spawn(function() print("spawned") task.wait(0.01) print("woke") end)
print("main")'
# spawned
# main
# deferred
# woke
# delayed
```

This holds for every `neoc run` (a file, `-e`, a package, a compiled executable):

- **`@lute/task` is there**, as Lute builds it: `spawn`, `defer`, `resume`, `deferSelf`, `wait` and `delay`, over real Luau threads. They take a function or a thread, `wait` and `delay` take seconds or a `@lute/time` Duration, and the errors read as Lute's.
- **Timers fire in the order they were set**, as libuv's do. `task.wait` and `task.delay` share one queue, so `task.delay(0, f)` followed by `task.wait()` runs `f` before the wait returns. Each `task.delay` of a thread is a resume of its own, as in Lute: two delays of one coroutine resume it twice. Closing the thread drops its delays.
- **`std:task` tasks share the queue.** A deferred task no longer waits for the one deferred before it to end. Deferred tasks start in the order they were queued and take turns whenever one waits.
- **A run waits for the threads the script leaves.** A `std:task` task or an `@lute/task` thread still waiting when the main script returns runs to its end. They used to be cancelled. An open `@lute/fs` watcher keeps the run going until it is closed. A script error still ends the run at once, with status 1. A thread that fails is reported on stderr once, when it fails, the others go on, and the run then exits 1. A failed `std:task` task is reported unless the script awaits it in the same turn, as `local t = task.spawn(f) t:await()` does. Once reported, it makes the run exit 1 even if the script awaits it later.
- **Ctrl-C and SIGTERM end a run**, as Ctrl-C ends Lute's. The first signal fires the shutdown signal of `std:workers`. A script waiting on it (`workers.on_shutdown():wait()`) gets to clean up, and the run ends when its work has. Any other run ends there, with status 130 for SIGINT or 143 for SIGTERM. A second signal ends the run at once. This holds for a script that never yields too (`while true do end`): the signals are handled on a thread of their own. Before runs drained, only a script that blocked in its main chunk could ignore Ctrl-C (open question 21, now settled with this rule).
- **Calls that wait no longer block the others.** `@lute/fs`, `@lute/process.run` and `system`, and `@lute/io` yield the calling thread while the system works, as in Lute. A script that opens a FIFO for reading while a task writes to it now goes on, where it used to hang. `fs.close` on a handle another thread is reading no longer stops every thread until that read ends. `@lute/io.write` calls reach the output in the order they were made. An `@lute/io.read` whose coroutine is closed no longer keeps the program alive until its input closes, and what was read for it goes to the next read.
- **Where a script cannot yield, a call that waits fails**, as in Lute: in a `table.sort` comparator, a `string.gsub` callback or a metamethod, `@lute/fs`, `@lute/io` and `@lute/process` calls raise "attempt to yield across metamethod/C-call boundary". They were synchronous before.
- **A coroutine you resume yourself yields back to you when it waits**, as in Lute: `coroutine.resume` returns `true`, and the scheduler resumes the coroutine when its wait is over. This holds for `std:*` calls as well as `@lute/*` ones, in the main script of a `neoc run` and in its tasks and threads. A `std:task` task the script resumes itself this way is still that task, and its handle still sees it end.
- **Cancelling a task, or closing its thread, lets go of what it waited on at once.** This holds while it waits and once a wake has queued it, before its turn. A child process it was waiting for is killed, an HTTP request is closed, and a delayed task's timer leaves the queue. Before, they lived until the collector reached the thread.
- **A task runs in the tracing span it was started in**, after every wait, as `lib:tracing` promises.
- **A module may wait at its top level.** A module required by path or found by name through `package.path` may, for example, read a file with `@lute/fs` before it returns. Two threads that require the same module while it waits share that one run and its result. If the thread loading it is closed or cancelled first, the threads waiting for it get an error, and the next `require` loads the module again. Two threads that each wait for the module the other is loading fail with the loop error ("loop or previous error loading module") instead of waiting for ever. Lute v1.0.0 refuses this ("module can not yield"). neoc allows it while the Lute scoreboard's driver loads test files with `require`, where `lute test` uses `@std/luau.loadModule`. Do not rely on it in code that must also run on Lute.
- **`coroutine.close` is back.** Closing a scheduler thread lets it go. A `std:task` task closed that way ends as cancelled, and whoever awaits it goes on.

In practice, a Lute script that leaves `task.delay` timers or deferred threads behind runs the same on neoc as on Lute, and Ctrl-C stops it. A neoc script that relied on its last `task.delay(60, ...)` being dropped when it returned now waits for it, so cancel what you do not want to run (`t:cancel()`). A server that should shut down cleanly on Ctrl-C waits on `workers.on_shutdown()`.

Some behaviour still differs from Lute:

- A script error ends the run at once, where Lute reports it and finishes the other threads.
- Any failed thread makes the run exit 1. Lute exits 1 only when the failure was the last thing left to run.
- A thread waiting in a call that something else resumes (`task.resume(t)` while `t` is in `task.wait(1)`) goes on waiting for that call. Lute returns from the wait at once, and its timer resumes the thread again later.

NeoCloud apps get `coroutine.close` too, and a cancelled task lets go of its call at once. The platform drives their handlers as before. In a handler (outside a `std:task` task), a `std:*` call in a coroutine the app resumes itself still does not yield back: it hands the resumer an internal value. `@lute/*` calls do yield back there.

Evidence: [feature 024](../../../crates/neoc/features/024-rely-on-exit-status.feature), the `@lute/task` tests in `crates/neoc-vm-lute-native/task/src/lib.rs`, the scheduler tests in `crates/neoc-vm/tests/it/scheduler.rs`, the `@lute/fs` tests `a_fifo_read_waits_for_the_writer_thread`, `closing_a_handle_another_thread_reads_lets_the_others_run` and `a_watcher_calls_back_until_it_is_closed`, the `@lute/process` test `a_process_is_killed_when_its_task_is_cancelled_or_its_thread_closed`, the `@lute/io` tests in `crates/neoc/tests/cli.rs`, the `require` tests `concurrent_requires_share_one_run_and_a_named_module_may_wait`, `closing_the_thread_that_loads_a_module_wakes_its_waiters_and_lets_it_load_again` and `a_require_loop_across_threads_fails_instead_of_waiting_for_ever` in `crates/neoc-vm-core/src/package.rs`, and Lute's own `tests/lute/task.test.luau` and `tests/std/fs.test.luau`, which pass on neoc (`scripts/lute.sh run scripts/lute-tests.luau`).
