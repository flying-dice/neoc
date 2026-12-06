# 2026-12-06 · Threads run in Lute's order, and a run waits for them

neoc's scheduler now runs threads the way Lute's run loop does (`lute/runtime/src/runtime.cpp`, pinned at v1.0.0), on tokio. There is one queue of threads that are ready to run. `task.defer` puts a thread at its back; `task.spawn` runs it inside the call until it first waits. Each turn takes in whatever finished meanwhile (a timer, a file read, a child process), queues the threads that were waiting for it, and then resumes one thread from the front. `coroutine.close` is back, and a run lasts until no work is left. This supersedes the [2026-12-06 entry on the built-ins](2026-12-06-lutes-built-ins-read-only.md) on `coroutine.close`.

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
- **`std:task` tasks share the queue.** A deferred task no longer waits for the one deferred before it to end. Deferred tasks start in the order they were queued and take turns whenever one waits.
- **A run waits for the threads the script leaves.** A `std:task` task or an `@lute/task` thread still waiting when the main script returns runs to its end. They used to be cancelled. An open `@lute/fs` watcher keeps the run going until it is closed. A script error still ends the run at once, with status 1. A thread that fails is reported on stderr when it fails, the others go on, and the run then exits 1.
- **Calls that wait no longer block the others.** `@lute/fs`, `@lute/process.run` and `system`, and `@lute/io` yield the calling thread while the system works, as in Lute. A script that opens a FIFO for reading while a task writes to it now goes on, where it used to hang.
- **A coroutine you resume yourself yields back to you when it waits**, as in Lute: `coroutine.resume` returns `true`, and the scheduler resumes the coroutine when its wait is over.
- **A module required by path may wait at its top level**, as in Lute. For example, `require("./config")` may read a file with `@lute/fs`.
- **`coroutine.close` is back.** Closing a scheduler thread lets it go. A `std:task` task closed that way ends as cancelled, and whoever awaits it goes on.

In practice, a Lute script that leaves `task.delay` timers or deferred threads behind runs the same on neoc as on Lute. A neoc script that relied on its last `task.delay(60, ...)` being dropped when it returned now waits for it, so cancel what you do not want to run (`t:cancel()`).

Some behaviour still differs from Lute:

- A script error ends the run at once, where Lute reports it and finishes the other threads.
- Any failed thread makes the run exit 1. Lute exits 1 only when the failure was the last thing left to run.

NeoCloud apps get `coroutine.close` too. The platform drives their handlers as before.

Evidence: [feature 024](../../../crates/neoc/features/024-rely-on-exit-status.feature), the `@lute/task` tests in `crates/neoc-vm-lute-native/task/src/lib.rs`, the scheduler tests in `crates/neoc-vm/tests/it/scheduler.rs`, the `@lute/fs` tests `a_fifo_read_waits_for_the_writer_thread` and `a_watcher_calls_back_until_it_is_closed`, and Lute's own `tests/lute/task.test.luau` and `tests/std/fs.test.luau`, which pass on neoc (`bun scripts/lute-tests.ts`).
