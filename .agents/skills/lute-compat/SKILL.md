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
| Executable spec | `cargo test -p neoc --test features` (Docker running for `@needs-docker`, the network once for `@needs-lute`, which fetches the pinned Lute; CI runs `@needs-docker` on Linux and `@needs-lute` on Linux and macOS) | each story criterion as Gherkin against the built neoc; feature 030 compares scripts with Lute's own image |
| Coverage | `scripts/lute-coverage.sh` | both gates (white box, black box) over the Lute code; read missed lines as missing scenarios or dead code; exits 1 while any line is missed |
| Performance against Lute | `crates/neoc/benchmarks/lute/bench.sh` | Lute's library (`@std`, `@batteries`) and `@lute/*` on neoc, paired against a release build of the pinned Lute (the published arm64 binary is unoptimised); the only performance reference for the Lute work |
| Rust | `cargo fmt --check`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>` for each crate touched; `cargo deny check` | house lints (no `unsafe_code` outside a documented FFI crate, no `unwrap`/`expect`/`panic`) and the dependency policy |

Measurements are local evidence (Docker on the developer's machine); label them so.

## The loop

1. **Pick the next step** from story 030's plan. Fan out steps whose crates do not overlap; run dependent ones in order. A step that turns up a product decision records it on the plan page when it hits it: ask the user then, with a recommendation, never up front.
2. **Open a local pull request**: a branch `lute-pr/<n>-<slug>` cut from `lute` (or from the pull request it builds on). Nothing is pushed.
3. **Brief one worker per step** in its own worktree (the template below). Routine module work goes to a cheaper model; the scheduler, the require resolver, FFI and integration go to the strongest.
4. **Take the worker's branch into the pull request** and re-run the key gate yourself (the scoreboard at least): a report is a claim, not a fact. Remove the worker's worktree and branch at once; each costs 4-6 GB.
5. **Record on the plan**: tick the step, add a scoreboard row, add each decision and known difference from Lute to "Decisions made along the way". Update memory's state line.
6. **Review once per pull request**, when it is ready, with Codex and a Claude reviewer at the same time (commands below). Give the reviewer the branch and story 030, never the builder's summary. Merge their findings into one fix list for one worker; re-review only when the fixes were substantial (a focused Codex review of the fix commit is enough).
7. **Integrate** the latest `lute` into a pull request that was cut earlier before reviewing it; conflicts in the core go to the strongest model.
8. **Merge** with `git merge --no-ff` into `lute` and a message that reads as the pull request: what it delivers, steps ticked, scoreboard before and after, what review found and how it was settled.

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

Always pass `sandbox_mode = "read-only"`: the user's Codex default is full access. The Claude reviewer gets the branch range, story 030, `.agents/skills/fd-review/SKILL.md`, and an instruction to verify each finding with a reproduction before reporting it. While a reviewer may build in the main checkout, do not switch its branch: take worker branches into other pull requests through a separate coordinator worktree.

## Pitfalls already hit

- Agent worktrees start at `develop`; a worker that forgets to reset builds against the wrong base.
- A worker may create its worktree inside the `lute` submodule; fetch its commit from `.git/modules/crates/neoc-vm-lute/lute`.
- Windows-only code is not compiled on a Mac; Linux code is checked in a `rust:<toolchain>` container (target directory in a named volume, removed after).
- Docker Desktop can hang; force-kill `com.docker.backend` and relaunch.
- Every engine-wide change (sandbox globals, chunk names, the scheduler) also reaches NeoCloud apps (`crates/neocloud/crates/sandbox`): run its tests and check what an app can now reach.
- Benchmarks against a published binary: check how it was built before trusting a ratio.
