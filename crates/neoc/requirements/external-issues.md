# Issues found in external projects

An internal log of defects and limits found in projects neoc depends on or follows: Lute (the reference, pinned at `crates/neoc-vm-lute/lute`), Luau, mlua, and any other. We keep this log rather than filing upstream (the user, 2026-12-07).

Each entry says what the project does, how to see it, what neoc does instead, and where it was found. When a decision record settles how neoc responds, the entry links it; otherwise it links the story or design that records the choice.

Add an entry when something external turns out to be a bug, or a missing capability that cost us a workaround. A difference from Lute that neoc matches on purpose is not an entry; it belongs in [story 030](stories/030-run-my-lute-project-unchanged.md)'s known differences.

## Lute v1.0.0

### An uncaught error after a wait exits 0

- **What:** a script that raises an uncaught error after it has waited on anything (`task.wait`, a file or process call) prints the error and stacktrace but exits with status 0. The same error before any wait exits 1.
- **See it:** `local task = require("@lute/task"); task.wait(0); error("after a wait")` under `lute run` exits 0; `error("before a wait")` exits 1.
- **neoc:** exits 1 in both cases (the user, 2026-12-07). Recorded as a known difference in [story 030](stories/030-run-my-lute-project-unchanged.md); no decision record.
- **Found:** porting the scoreboard to Luau (local PR 13), 2026-12-07. The Luau scoreboard catches its own errors and exits 1, so a crash cannot pass a gate on Lute.

### The arm64 release binary is unoptimised

- **What:** the release job for arm64 configures its build directory twice and loses `Release`, so the published arm64 binary (and `ghcr.io/luau-lang/lute:bin-1.0.0` on arm64) runs plain Luau 4-5x slower than v1.0.0 built as a release.
- **See it:** [benchmarks/lute/results/2026-12-06-lute-reference.md](../benchmarks/lute/results/2026-12-06-lute-reference.md).
- **neoc:** benchmarks compare against Lute built from its tag as a release (`crates/neoc/benchmarks/lute/Dockerfile`); [decision 026](decisions/026-lute-is-neocs-reference.md) names Lute as the reference. Tooling uses the published binary, where speed does not matter.
- **Found:** 2026-12-06.

### Limits that cost a workaround

Found writing repository tooling in Luau for Lute (local PR 13, 2026-12-07):

- **`process.run` gives no process id and no way to kill a child.** The scoreboard tags each run with a unique token and stops a run past its timeout by command line (`pkill -f`, or `Stop-Process` on Windows).
- **`process.run` cannot close a child's stdin.** Each child's stdin is a pipe nothing writes to.
- **A script cannot write to stderr.** The scoreboard writes its few stderr lines through a child shell.

## Luau

### Bytecode is not verified when it is loaded

- **What:** Luau trusts bytecode it is given, so a crafted chunk can escape the sandbox.
- **neoc:** never runs bytecode from a file, and `@lute/luau`'s `load` accepts only results compiled in the same process: [decision 015](decisions/015-never-run-luau-bytecode.md).

## mlua 0.12.2

### Async wrappers take `coroutine.yield` from the script's globals

- **What:** mlua builds each async function's wrapper with `globals().coroutine.yield`. In an engine whose globals are the script's own table, a script that sets `coroutine = nil`, or a fake `yield`, before a module's first use breaks or hijacks every async call.
- **neoc:** mlua-ir lets the host make every async function (`Host::async_function`, mlua-ir 68e9248, 22c03a3, f54e066), and neoc makes them over the frozen built-ins: [design 008](designs/008-module-authoring-process.md) gap C4, module track M2 and M3 in [story 030](stories/030-run-my-lute-project-unchanged.md); [story 001](stories/001-run-with-only-allowed-modules.md) criterion 7 holds it. A native module loaded at run time still links its own mlua-ir without neoc's host (pending).
- **Found:** module authoring analysis, 2026-12-06.

### Require hands a configuration over once, then asks again on a retry

- **What:** when Luau's first buffer is too small for a `.luaurc` or `.config.luau`, mlua's require takes its cached copy on the first ask and calls the implementer's `config()` again for the retry. An implementer that hands its bytes over once loses the aliases of any configuration over about 1 KiB.
- **neoc:** keeps the bytes until resolution moves on (`crates/neoc-vm-core/src/luau_require.rs`, with a test over 4 KiB); [decision 027](decisions/027-resolve-modules-by-luau-require-by-string.md) is the resolver.
- **Found:** review of local PR 7, 2026-12-07.
