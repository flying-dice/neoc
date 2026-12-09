---
name: lute-compat
description: Run neoc's Lute-compatibility work as fanned-out local pull requests: pick the next step of story 030, brief workers in isolated worktrees, gate on Lute's own test files, the features, coverage and paired benchmarks, review with Codex and Claude together, integrate and merge into the `lute` branch. Use when coordinating or doing any step of making neoc a drop-in replacement for Lute, or when adding a gate or a worker to that process.
---

# Lute compatibility, fanned out

neoc is becoming a drop-in replacement for [Lute](https://github.com/luau-lang/lute): Lute's APIs behave the same on neoc, and neoc's own `@neoc/*` library, toolchain and zero trust sit on top (decision 025). This skill is the process the first twelve steps were built with, so later agents can fan out on it. It is a process skill: the product facts live in the requirements, not here.

## Where things are

| What | Where |
| --- | --- |
| Goal, plan (numbered steps), decisions made along the way, scoreboard history | `crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md` |
| Product decisions (025-032 are the Lute ones) | `crates/neoc/requirements/decisions/` |
| Defects and limits found in Lute, Luau, mlua and other external projects (an internal log; we do not file upstream) | `.issues/<project>/`, one file per issue ([README](../../../.issues/README.md)) |
| Lute, pinned (the reference: read, never edit) | submodule `crates/neoc-vm-lute/lute` (v1.0.0) |
| Lute's Luau library, embedded unchanged | `crates/neoc-vm-lute` |
| Native `@lute/*` modules, one crate each | `crates/neoc-vm-lute-native/<module>` (`neoc-vm-lute-<module>`), registered through `neoc_vm_core::lute`, linked from `crates/neoc-vm/src/modules/mod.rs` |
| Require by path (Luau require-by-string) | `crates/neoc-vm-core/src/luau_require.rs` |
| Scheduler (Lute's `task` order on tokio) | `crates/neoc-vm-core/src/scheduler.rs` |
| Repository tooling: Luau, run by the pinned Lute (v1.0.0's release binary, digest-checked, cached in `.tools/`), and unchanged on neoc too; never bun or Python | `scripts/lute.sh` (`scripts/lute.ps1` on Windows), `scripts/lute-tests*.luau` |

## The gates

A step is done when its gates pass. Run them from the repository root.

| Gate | Command | What it proves |
| --- | --- | --- |
| Scoreboard | `cargo build -p neoc && scripts/lute.sh run scripts/lute-tests.luau --at-least "$(cat scripts/lute-tests.floor)"` (add `--neoc "$CARGO_TARGET_DIR/debug/neoc"` when the target directory is elsewhere) | Lute's own test files pass on neoc, run as `lute test` runs them; the floor only rises |
| Scoreboard self-check | `scripts/lute.sh run scripts/lute-tests.check.luau` (same `--neoc`) | the scoreboard tells passing from failing |
| Paired suites (story 037) | `cargo build -p neoc && scripts/lute.sh run scripts/lute-paired.luau` (add `--neoc <path>` when the target directory is elsewhere; it also reads `$CARGO_TARGET_DIR`); its parsing and verdict: `scripts/lute.sh run scripts/lute-paired.test.luau` | Lute's `tests/std` and `tests/batteries` files (found by walking, no list) run one by one on Lute v1.0.0 and on neoc, compared file by file and case by case with the reporters' own counts; fails on a missing, unfinished or zero-case file, a case total that differs between the runtimes or from `lute test tests/std tests/batteries`, a failed case on Lute, one on neoc outside `scripts/lute-tests.gaps.json` (a listed case that passes fails too), and a public `@lute/*` member (names and types, `scripts/lute-surface.probe.luau`) that differs without a reason in `scripts/lute-surface.variances.json`. The recorded baseline (`scripts/lute-paired.baseline.txt`) must all be present, the exception list must be exactly the approved three, and a scoreboard report with a duplicate row or a non-zero or signalled exit fails. CI runs it in the Linux `test` lane. A host that refuses symlinks fails `FsSuite.linkAndSymlinkAndCopy` on both runtimes, and the gate with it |
| Executable spec | `cargo test -p neoc --test features` (Docker running for `@needs-docker`, the network once for `@needs-lute`, which fetches the pinned Lute; CI runs `@needs-docker` on Linux and `@needs-lute` on Linux and macOS) | each story criterion as Gherkin against the built neoc; feature 030 compares scripts with Lute's own image |
| Coverage | `scripts/lute.sh run scripts/lute-coverage.luau`; one crate: `scripts/lute.sh run scripts/lute-coverage.luau <out> both <package>` | both gates (white box, black box) over the Lute code, or over one crate's source driven by its own features ([below](#per-crate-features-and-coverage)); read missed lines as missing scenarios or dead code; exits 1 while any line is missed. On a Windows host the script holds every path with forward slashes and finds a crate by `cargo metadata` workspace membership and its absolute manifest path (the percent-encoded `path+file:///F:/...` package id is not compared); run it from Git for Windows' shell with the Unix tools on PATH, and expect the black box to run only the scenarios that apply there (the `@linux`, `@macos` and `@unix` ones do not), so it is a report on Windows, not a gate. `<out>` must be a new or empty folder (the script marks it, and refuses a folder holding anything else, or one it cannot list), and holds one scope's reports: a crate's, or the Lute-wide run's. The scope is written into the mark when the folder is claimed; a run of another scope there, `summary` included, is refused, and so is a mark with no scope (an out-dir from before the rule: give a new one). A gate run claims the folder (`summary` claims nothing), and runs that share a folder go one after another, never at once. The script's own rules (marker test names, the out-dir) are checked on fixtures by `scripts/lute-coverage.check.sh`, which CI's `lint` job runs |
| Performance against Lute | `crates/neoc/benchmarks/lute/bench.sh` | Lute's library (`@std`, `@batteries`) and `@lute/*` on neoc, paired against a release build of the pinned Lute (the published arm64 binary is unoptimised); the only performance reference for the Lute work |
| Rust | `cargo fmt --check`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>` for each crate touched; `cargo deny check` | house lints (no `unsafe_code` outside a documented FFI crate, no `unwrap`/`expect`/`panic`) and the dependency policy |

Measurements are local evidence (Docker on the developer's machine); label them so.

## Per-crate features and coverage

Every runtime crate (`crates/neoc-vm*`: each `@lute/*` module, the engine, `std:*`, `lib:*`) carries its own
specification and is held to both coverage gates on its own source. `crates/neoc-vm-lute-native/process` is the
template; copy its shape.

- **Layout.** `README.md` at the crate root (what the module is, its Lute reference: the `definitions/*.luau` file and
  the C++, how to run its tests) and `features/*.feature` beside it. One feature per capability, written as a user
  story ("As a script author I want to run a program and read what it wrote"). Each expected output is what the pinned
  Lute prints for the same script: check it against Lute's image (`ghcr.io/luau-lang/lute:1.0.0`, digest in
  `crates/neoc/tests/features.rs`) when writing the scenario, and on macOS against the pinned Lute
  (`scripts/lute.sh`), and say so in the feature's description. Where neoc differs on purpose, the feature says so and
  story 030 records it.
- **Errors in the features, variants in the units.** The rule is that edge variants (each number format, each field,
  each index an error names) belong to the unit tests. The black-box gate pulls the other way: every error line must
  be reached by a scenario. Settle it so: one capability-level "refused in Lute's words" scenario per entry point, with
  one example of each documented error class, and no two of the same class (`process options must be a table`,
  `Invalid stdio kind`, `process option 'env' must be a table`, one `string expected`). Every other variant is a unit
  test.
- **The runner.** The features run against the built `neoc` binary, as a user runs it, in `neoc`'s cucumber suite
  (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every crate under `crates/neoc-vm*` by its
  `Cargo.toml` (a README edit cannot switch a suite off). No test target in the crate, no `neoc-vm` dev-dependency (it
  would build the crate twice). A scenario writes a script, runs `neoc run --allow <module> main.luau` (grants as a
  user gives them) and checks stdout, stderr and the exit status. Reuse the suite's steps; add a generic step there
  only when none fits, and keep it generic (`a copy of neoc at`, `the process whose id is in <file> has ended`). Tags,
  on a scenario or on the whole Feature: `@unix` for anything that runs `sh` or `perl`, `@macos`/`@linux` for a
  platform's own answer, `@needs-docker` for a live comparison with Lute's image. `@lute-bug` pins neoc's behaviour where Lute is buggy (the scenario cites its `.issues/lute/<file>.md`, in a comment or its text; the runner fails one that cites no file or a file that is not there) and is not compared with Lute; `@neoc-only` marks a neoc-only capability (a grant, a limit, an absent function) that Lute has no counterpart for. Short loop: `cargo test -p neoc
  --test features -- --input "$PWD/<crate>/features/*.feature"`; `--input` also takes one feature file or a folder by
  its plain path (`--input "$PWD/<crate>/features/<story>.feature"`).
- **Scenarios own their environment.** The runner keeps the caller's environment apart from `HOME` and neoc's own
  variables, so a scenario sets what its script depends on: `SHELL=/bin/sh` for POSIX command lines (a `Background`
  does it for a whole feature), every proxy variable a client reads when it tests proxies (empty counts as unset). A
  process counts as ended once `ps` shows it gone or a zombie, since a container's first process may reap no orphan;
  a `ps` that fails (BusyBox has no `-p`) or sees no process at all is an error, never an end, and a script that asks
  `ps` itself treats its silence the same way. A scenario that checks something happened while the script ran asserts
  it from inside the script, after it has seen the thing it acts on (a resume that succeeded, a live process id),
  since the end of the run would pass for it.
- **The black box first, in a container.** What the system does to neoc from outside a scenario can often set up in a
  container of Lute's image, with neoc and Lute side by side (`@linux @needs-docker`: the neoc under test, a Linux
  build, is copied in): `the container runs as the user <uid:gid>` (no entry in the password database), `the
  container's programs start without <VAR>`, `the container's system refuses the call <name>` (a seccomp filter that
  answers `EPERM`), then `I compare the script <file> under neoc and under Lute in Lute's image`. Files go in and out
  with `docker cp`, so the step works where the Docker client itself runs in a container, and an instrumented neoc's
  profile is copied back, so the Linux black box counts those lines.
- **Unit tests** live beside the code in `<file>_tests.rs` (`#[cfg(test)] #[path = "<file>_tests.rs"] mod tests;`),
  not counted by either gate. What would end or change the test program (an exit, the working folder, its environment,
  its own binary, a signal disposition) runs in a child: the test re-runs its binary on an `#[ignore]`d child test,
  with the environment it needs set on the child (see `in_a_child` in `process/src/lib_tests.rs`). A child run from
  another name of the binary uses a hard link, not a copy: Linux refuses to start a file that some process holds open
  for writing (`ETXTBSY`), and a sibling test that forks while the copy is written holds it so. Where a copy cannot be
  avoided (another file system), run it until it starts before the test uses it. A test that only sets variables and
  starts the test binary runs on every system; one that asserts what the C library answers names each library it
  asserts (`target_env = "gnu"`, `"musl"`, `target_vendor = "apple"`) and is compiled for those alone. A test of a
  cleanup checks the code under test cleaned up (the process is reaped: `waitpid` finds no such child), never cleans
  up itself first.
- **Coverage, both gates, 100% of the crate's `src/` lines**: `scripts/lute.sh run scripts/lute-coverage.luau <out> both <package>`.
  White box is `cargo llvm-cov -p <package> --lib` (unit tests alone). Black box is the instrumented `neoc` (`cargo
  llvm-cov show-env`) driven by that crate's features alone (`--child-run-only --input "$PWD/<crate>/features/*.feature"`, so
  neither the scoreboard nor another crate's scenarios count). Report each gate's per-file table before and after.
  The gate is run by hand for each local pull request; CI does not run it.
- **A seam, not a marker.** An error path that is awkward to reach gets a test. When only the system can fail it,
  reach it through a seam a unit test substitutes:
  - **A generic reader.** `Reader::start` takes `impl Pipe`; the test passes a pipe whose reads fail.
  - **The system call as a closure.** `until_ended` takes the `waitid`, and `Live::wait_until` the wait that blocks;
    the test passes one that is interrupted or refused.
  - **A lookup passed in.** `home_from` takes the account lookup; the test passes one that finds nothing.
  - **The real failure, made by the test.** The test reaps a child behind the wait's back, as the kernel does under an
    ignored `SIGCHLD`.

  A seam costs nothing and never changes what production does: a generic parameter or a function pointer, a trait
  with one production implementation, or `cfg(test)`. Never a runtime flag or an environment variable that a
  production path reads.

  Before calling a path unreachable, try to reach it from outside, and compare what neoc and Lute do there. Each of
  this crate's former exclusions could be reached, and two hid parity bugs: an ignored `SIGCHLD` broke `run` on Linux,
  and so did a sandbox that refuses `waitid` (Lute never calls it). Three of its unit-only lines are reached from
  outside on Linux, in a container: no `HOME` and no account, a refused `waitid`, a refused `wait4`; and so is a line
  only macOS had reached, `execPath` failing, under a filter that refuses to read `/proc/self/exe`. Run the gate on
  Linux too (in a `rust` container with the Docker socket and CLI): a line one system never takes shows only there.
- **Markers**, each with its reason, at the end of the line or on comment lines just above it. The coverage script
  drops the marked lines from the gate the marker names, lists each one with its reason and unit test, and counts each
  crate's markers for each system (`excluded`; `unit-only`: out of the black box there; `black-box`: an `except`
  marker that names it) in a table and in `<out>/markers.tsv`, one line per crate and system, so that the counts of
  several crates add up.
  - `// coverage-unit-only: <reason>` leaves the line out of the black box only. The reason names the system
    condition the built binary cannot be put in from outside, and why not ("hard to set up" is no reason), and ends
    with ``Unit test: `<path::to::test>` ``, the full name the test harness gives the test that reaches the line
    through a seam and asserts it (`spawn::tests::...`; the run fails unless `cargo test -p <package> --lib -- --list`
    lists exactly that name, so a stale path or a helper's name fails). The name is checked on each system that needs
    the test: one that compiles the line (it has a line record in that run's reports) and leaves it out of the black
    box (its `except` list does not name the system). There the test must reach the line, so it must be compiled
    there too. On any other system the name is listed as "not checked here": a line under `cfg(unix)` is not
    compiled on Windows, and neither is its `#[cfg(unix)]` test. A line compiled on a system whose unit tests cannot
    reach it there (a Unix-only seam) fails that system's white box anyway, and its name check fails with it. The
    list of tests, and the crate's folder, are written by a gate run and kept under `<out>` (`unit-tests/`,
    `package.tsv`), so `summary` reads them and runs no Cargo.
  - `// coverage-unit-only except linux[, windows]: <reason>` is the same where the black box reaches the line on the
    systems named (a container on Linux) and counts it there; the reason says why the others cannot. After a
    black-box run the script checks each line whose marker names that system: one the black box there does not hit,
    or a marker on a line with no code, fails the run. The other systems' lines are listed as not checked. No CI lane
    produces black-box coverage yet: the gate runs locally on macOS and in a Linux container (below), so until a lane
    does, the reviewer runs it in the container and keeps the check for `except linux` (and for `except windows`, by
    reading, until a Windows run produces coverage).
  - **The Linux container run**: a `rust:<toolchain>-bookworm` container with the Docker socket mounted, a Docker
    CLI that has `docker cp -q` (Docker 27, for example copied out of the `docker:27` image; bookworm's `docker.io`
    is 20.10 and has not), `llvm-tools-preview` and `cargo-llvm-cov`, the worktree mounted and the target
    folder in a named volume (removed after), runs `scripts/lute.sh run scripts/lute-coverage.luau <out> both <package>`; its
    `@linux @needs-docker` scenarios start containers of Lute's image beside it.
  - `// coverage-excluded: <reason>` leaves the line out of both gates. Use it for what no test can reach: a
    platform's branch, an abort or OOM path, a task join that fails only on a panic the code cannot raise.

  A line no test reaches and no reason excuses is a missing story or dead code. Delete dead code. Data, such as a
  table of libuv's error texts, is a table, not a `match`.
- **No coverage gaming.** Every test asserts what it runs. A covered line whose breakage no test catches is a gap.
  Check doubtful lines by mutation: break the line, see a test fail, revert. In the pilot, eight covered lines
  survived:
  - A filter with no test at its boundary: the 1024-byte `SHELL`, an empty `cwd`.
  - A conversion applied at a call site no test exercises: NUL truncation, CRLF on stderr.
  - A guard that did what the platform already does, and was wrong on glibc.
  - Two `flush()` calls with no effect: `std::process::exit` already writes Rust's and C's buffers out, and no module
    leaves a partial line in Rust's `stdout`. They were deleted.

  Neither shape code only to hide an unreached branch from the line count, nor fold an error path onto a covered line.

## The loop

1. **Pick the next step** from story 030's plan. Fan out steps whose crates do not overlap; run dependent ones in order. A step that turns up a product decision records it on the plan page when it hits it: ask the user then, with a recommendation, never up front.
2. **Open a local pull request**: a branch `lute-pr/<n>-<slug>` cut from `lute` (or from the pull request it builds on). Nothing is pushed.
3. **Brief one worker per step** in its own worktree (the template below). Workers are Sonnet (the user, 2026-12-07). Keep three or four heavy workers at most at once.
4. **Take the worker's branch into the pull request** and re-run the key gate yourself (the scoreboard at least): a report is a claim, not a fact. Keep the worker's worktree until the pull request is merged, so its fix rounds go to the same worker (`SendMessage`) with its context; then remove the worktree, its branch and its target directory (each costs 4-6 GB).
5. **Record on the plan**: tick the step, add a scoreboard row, add each decision and known difference from Lute to "Decisions made along the way". Update memory's state line.
6. **Review with Codex alone** (the user, 2026-12-07: no Claude reviewer), when the pull request is ready (commands below). Give it the branch and story 030, never the builder's summary. Its findings go to the same worker as one fix list. Every later round resumes the same Codex session, so the context is cached: record the `session id:` line from the first review's output. When rounds keep finding new edge cases without converging, and none changes the design or can pass a gate wrongly, park them in `crates/neoc/requirements/revisit.md` with the round history (post-mortem later: RCA, 5-whys, a committee) and merge.
7. **Integrate** the latest `lute` into a pull request that was cut earlier before reviewing it; conflicts in the core go to the strongest model.
8. **Merge** with `git merge --no-ff` into `lute` and a message that reads as the pull request: what it delivers, steps ticked, scoreboard before and after, what review found and how it was settled.

**Every commit is `fd-shockwave-bot <shockwave@flying-dice.com>`**, the coordinator's included (merges, integration fixes, story and doc updates), never the checkout's own git identity: commit with `git -c user.name=fd-shockwave-bot -c user.email=shockwave@flying-dice.com commit …`, and end each message with the `Co-Authored-By` line.

## Worker brief

The brief is the worker's only context. Always include:

- **First commands**: `git reset --hard <pull request branch>` (agent worktrees are cut from `develop`, not from your branch) and `git submodule update --init crates/neoc-vm-lute/lute` plus any skill submodule it reads (`.agents/skills/fd-build`, `fd-plan`, `performance-baseline`, `tune-neoc-module`).
- **Goal and target**: the step, the Lute test files it should turn green, the scoreboard command.
- **Decided / ruled out**: Lute's C++ implementation is the reference where it differs from its `.luau` definitions; unbuilt functions are absent, never stubbed; errors are plain Lua strings (`neoc_vm_core::lute::function`); waits yield (`neoc_vm_core::lute::async_function`); new crates use `neoc_vm_core::mlua`, never a direct `mlua` dependency (`deny.toml`); one grant per module (decision 031); `luau.load` takes only in-process compile results (decision 015).
- **Ownership**: the files it may change and the files other workers own right now.
- **Constraints**: commit as `fd-shockwave-bot <shockwave@flying-dice.com>` with the `Co-Authored-By` line; do not push; no permission or settings changes.
- **Verify**: the exact gates above that cover its change; paste the tails.
- **Report**: branch and commits, scoreboard count and new PASS lines, decisions to record, divergences from Lute, anything left.

## Review commands

```sh
codex review --base lute --title "<pull request title>" \
  -c model='"gpt-6.2-sol"' -c model_reasoning_effort='"high"' \
  -c sandbox_mode='"read-only"' -c approval_policy='"never"'
```

Always pass `sandbox_mode = "read-only"`: the user's Codex default is full access. A follow-up round resumes that session:

```sh
codex exec resume <session id> "<what changed since your last review, the commits, the question>" \
  -c model='"gpt-6.2-sol"' -c model_reasoning_effort='"high"' \
  -c sandbox_mode='"read-only"' -c approval_policy='"never"'
```

While a reviewer may build in the main checkout, do not switch its branch: take worker branches into other pull requests through a separate coordinator worktree.

## Pitfalls already hit

- Agent worktrees start at `develop`; a worker that forgets to reset builds against the wrong base.
- A worker may create its worktree inside the `lute` submodule; fetch its commit from `.git/modules/crates/neoc-vm-lute/lute`.
- Windows-only code is not compiled on a Mac; Linux code is checked in a `rust:<toolchain>` container (target directory in a named volume, removed after).
- Docker Desktop can hang; force-kill `com.docker.backend` and relaunch.
- Every engine-wide change (sandbox globals, chunk names, the scheduler) also reaches NeoCloud apps (`crates/neocloud/crates/sandbox`): run its tests and check what an app can now reach.
- Benchmarks against a published binary: check how it was built before trusting a ratio.
