# neoc-vm-lute-task: `@lute/task`

Lute's `@lute/task` module for neoc: `spawn`, `defer`, `resume`, `deferSelf`, `wait` and `delay` over real Luau threads,
on neoc's scheduler (Lute's run loop on tokio). A script loads it with `require("@lute/task")` once it is granted
(`neoc run --allow @lute/task`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with everything the
module can do, which is running code later, on threads and timers of its own, and keeping the run alive until it has
finished ([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/task.luau`: the API.
- `lute/task/src/task.cpp`: the behaviour, which wins where it differs from the definitions: `LuaThread` (the thread a
  routine runs on, `resume`, `defer`), `lua_spawn`, `lua_defer`, `lute_resume`, `lua_deferSelf`, `lua_delay`,
  `lua_wait` and `yieldLuaStateFor` (a libuv timer), and `Task::pushLibrary` (the table, made read-only).
- `lute/runtime/src/runtime.cpp`: the turn order the module's behaviour rests on. A deferred thread goes to the back of
  the queue of running threads, each turn resumes the thread at the front, and a timer's resume goes to the back of the
  queue when it fires. neoc's order is the same ([story 030](../../neoc/requirements/stories/030-run-my-lute-project-unchanged.md),
  PR 21).

Where Lute has a bug, neoc keeps its own behaviour and logs the bug in `.issues/lute/`; each scenario that pins neoc's
side is tagged `@lute-bug`, cites the file and is not compared with Lute:

- `task.delay` returns a function, never the thread it is documented to return
  (`task-delay-returns-a-function-not-the-thread`);
- the libuv timer of a thread closed with `coroutine.close` keeps the run alive until it fires
  (`the-timer-of-a-closed-thread-keeps-the-run-alive`); neoc lets it go at once;
- a thread that fails sets the exit status only when it ends the run
  (`a-thread-that-fails-sets-the-exit-status-only-when-it-ends-the-run`); neoc exits 1 for every one;
- a negative time converts to milliseconds with undefined behaviour (`a-negative-wait-converts-with-undefined-behaviour`);
  neoc waits no time.

Lute has no `task.cancel`: a thread is cancelled with `coroutine.close`.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, the six functions, the `deferSelf` chunk, the time arguments (a number or a `@lute/time` `Duration`) |
| `src/lib_tests.rs` | unit tests: the scheduler's order, the limits the features leave out (a closed thread's timers, a wait where the script may not yield, an embedded engine's main chunk), and each refusal |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau script
through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status. Each
expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run <file>`). No scenario orders two
threads by sleeping: each turn is a `wait()` of no time or a `deferSelf`, and where deadlines tell threads apart they are
hundreds of milliseconds apart. The features run in `neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which
finds the `features/` folder of every runtime crate. The unit tests cover what the binary cannot be put in from outside
and the variants the stories leave out.

The scheduler beneath this module (`neoc-vm-core/src/scheduler.rs`) has races of its own that are parked under the
user's decision (`crates/neoc/requirements/revisit.md`); no scenario here depends on one.

```sh
# the unit tests
cargo test -p neoc-vm-lute-task

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/task/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-task both neoc-vm-lute-task
```
