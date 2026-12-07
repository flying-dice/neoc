# Issues found in Lute

An internal log of defects and limits found in Lute v1.0.0 (the reference pinned at `crates/neoc-vm-lute/lute`) while making neoc a drop-in replacement for it. We keep this log rather than filing upstream (the user, 2026-12-07). Each entry says what Lute does, how to see it, and what neoc does instead.

Add an entry when a comparison with Lute turns up behaviour that is a bug, or a missing capability that cost us a workaround. A difference neoc matches on purpose is not an entry; it belongs in [story 030](stories/030-run-my-lute-project-unchanged.md)'s known differences.

## Defects

### An uncaught error after a wait exits 0

- **Lute:** a script that raises an uncaught error after it has waited on anything (`task.wait`, a file or process call) prints the error and stacktrace but exits with status 0. The same error before any wait exits 1.
- **See it:** `local task = require("@lute/task"); task.wait(0); error("after a wait")` under `lute run` exits 0; `error("before a wait")` exits 1.
- **neoc:** exits 1 in both cases (the user, 2026-12-07: keep exit 1). Recorded as a known difference in story 030.
- **Found:** porting the scoreboard to Luau (local PR 13), 2026-12-07. The Luau scoreboard catches its own errors and exits 1 so a crash cannot pass a gate on Lute.

### The arm64 release binary is unoptimised

- **Lute:** the release job for arm64 configures its build directory twice and loses `Release`, so the published arm64 binary (and `ghcr.io/luau-lang/lute:bin-1.0.0` on arm64) runs plain Luau 4-5x slower than v1.0.0 built as a release.
- **See it:** [benchmarks/lute/results/2026-12-06-lute-reference.md](../benchmarks/lute/results/2026-12-06-lute-reference.md).
- **neoc:** benchmarks compare against Lute built from its tag as a release (`crates/neoc/benchmarks/lute/Dockerfile`). Tooling uses the published binary, where speed does not matter.
- **Found:** 2026-12-06.

## Limits that cost a workaround

Found writing repository tooling in Luau for Lute v1.0.0 (local PR 13, 2026-12-07):

- **`process.run` gives no process id and no way to kill a child.** The scoreboard tags each run with a unique token and stops a run past its timeout by command line (`pkill -f`, or `Stop-Process` on Windows).
- **`process.run` cannot close a child's stdin.** Each child's stdin is a pipe nothing writes to.
- **A script cannot write to stderr.** The scoreboard writes its few stderr lines through a child shell.
