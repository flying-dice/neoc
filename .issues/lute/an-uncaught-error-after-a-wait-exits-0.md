# An uncaught error after a wait exits 0

- **What:** in Lute v1.0.0, a script that raises an uncaught error after it has waited on anything (`task.wait`, a file or process call) prints the error and stacktrace but exits with status 0. The same error before any wait exits 1.
- **See it:** `local task = require("@lute/task"); task.wait(0); error("after a wait")` under `lute run` exits 0; `error("before a wait")` exits 1.
- **neoc:** exits 1 in both cases (the user, 2026-12-07). No decision record; recorded as a known difference in [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md).
- **Found:** porting the scoreboard to Luau (local PR 13), 2026-12-07. The Luau scoreboard catches its own errors and exits 1, so a crash cannot pass a gate on Lute.
