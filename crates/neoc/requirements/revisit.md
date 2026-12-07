---
type: revisit-log
status: "ACTIVE"
---

# Issues to revisit

neoc's own known gaps: things we chose not to finish, with the evidence needed to pick them up again. External projects' defects belong in [`.issues/`](../../../.issues/README.md). Story 030's known differences hold the places where neoc differs from Lute on purpose.

Each entry covers:
- **What:** the gap, and who it affects.
- **Why it is open:** the decision that left it open, with its date and source.
- **Evidence:** reviews, tests and commits.
- **To pick it up:** where to start.

Remove an entry when it is done, linking the change.

## One tokio runtime per VM is documented, not enforced

- **What:** a neoc VM's scheduler (`crates/neoc-vm-core/src/scheduler.rs`) assumes one tokio runtime drives it. An embedder that starts work on runtime A and then calls a scheduler function (`task.wait`, `defer`, a watcher, `serve`) from runtime B on the same VM is unsupported: the call may hang. Runtimes used one after another work only once the VM is drained. Work a dropped runtime left behind (a parked `@neoc/time.sleep` bound to its timer driver, say) is unsupported: it may fail, or stay queued. neoc's own CLI and NeoCloud each drive a VM from a single runtime and are unaffected.
- **Why it is open:** the user decided "one runtime per VM" (2026-12-07). Enforcing it, so that a second runtime gets a clear error instead of a hang, was tried in PR 21 rounds 9-12 and then dropped by the user's decision the same day, because each round of review found new races in the enforcement itself.
- **Evidence:** PR 21 on the `lute` branch, `pr21-round2`:
  - Rounds 7-8 (9bee14df, 110dad69) tried supporting several runtimes, first with a driver handover and then with one driver per runtime. Both had liveness races: an idle former driver took a callback's wake; a wait was left undriven when the replacement runtime went idle; a turn in flight was invisible to a driver about to sleep; a timer stayed bound to a runtime that had stopped.
  - Rounds 9-12 (aedd2ad6, 42d14338, 667243b8, 8f0890be) tried refusing a second runtime with `OTHER_RUNTIME`. Codex's findings, round by round:
    - the check and the claim were not atomic;
    - `serve` bound its port before the check;
    - a run outside any runtime panicked;
    - an aborted loop registered its waiter after the stop broadcast;
    - the check and the admission of work were separate (fixed with a single `claim` helper);
    - five more in round 12: an empty reservation released apart from the work check (a `defer` left queued and undriven); a stopped claim still admitting work; `wait_all` clearing the owner under a running `Scheduler::run`; no rollback when the loop failed to start; the globals not restored if a registration unwinds.
  - The code for each attempt is in those commits, and each finding's regression test is with it.
- **To pick it up:** design ownership as one state machine, with an owner, a driver and admitted work changing together under one lock, before writing any code. Write it as a design in `designs/`, with the races above as its acceptance cases. Consider making the VM hold a runtime handle given by the embedder, instead of discovering the caller's runtime.

## The scheduler's remaining races after PR 21 (post-mortem pending)

- **What:** four defects that Codex found by reading PR 21's last round (07d85f3e, the scheduler that ships). None has been reproduced in a test.
  1. A host wait hangs when an embedder's run fails or is timed out. `exec_async` calls `@neoc/task.wait` while `Scheduler::run` holds the driver; if the main chunk then errors, or the embedder drops the run, `Driving::drop` clears the driver and leaves the timer queued until another call starts a loop. On lute before PR 21, that wait used tokio directly and completed on its own (`scheduler.rs` near line 617).
  2. A run can end while its last turn is still running. On a multi-threaded runtime with an embedder loop beside a run, the loop can take the main chunk's last continuation just after the run's empty step. `release_if_done` then sees no work and returns `Ok(())` while the chunk runs, so an error from that turn can be missed (near line 1175).
  3. A callback-argument error stalls the loop. On a current-thread runtime, a deferred thread and a native callback whose argument builder fails are queued before the loop's first poll. The step logs the error and leaves the deferred thread ready, then sleeps: round 17 moved wakes to `notify_waiters`, which leaves no stored permit for the retry, where `notify_one` did. Introduced in round 17 (near line 1531).
  4. A thread closed with `coroutine.close` while parked in `@neoc/time.sleep` can leave the run waiting forever: `forget` removes the parked entry and drops the timer without waking the scheduler. This predates round 17 and can be triggered from a script (near line 1386).
  - Also noted: an explicit `wait_all` can leave pending waits suspended until another call starts a loop. Pending work on a dropped runtime is outside the documented contract (see the entry above).
- **Why it is open:** the user's decision (2026-12-07) after 17 review rounds. When review keeps going round on edge cases, park them, accept the state if the design is not affected, and move forward. None of the four changes the scheduler's design or contract; each is a defect within it.
- **Evidence:** PR 21 (`lute-pr/21-scheduler-order`, worked on `pr21-round2`), reviewed by Codex in one resumed session (`01a24fa9-e379-7d61-92da-570efbf8dd5b`), rounds 1-17. Each round found two to five P2s, mostly in rare interleavings:
  - rounds 1-6: Lute's turn order; the wait that cannot yield; a stopped loop;
  - rounds 7-8: several runtimes;
  - rounds 9-12: enforcing one runtime (dropped, see above);
  - round 13: the panic-safe globals swap;
  - rounds 14-16: loop startup failures, then the step function made at install, which removed the failure point;
  - round 17: wakes reaching every driver, and the locked release.
  - Review files: `pr21*-codex.md` from the coordinator's scratchpad (not kept in the repository).
- **Post-mortem pending:** root-cause analysis and 5-whys on why the scheduler kept producing races (shared mutable state across the run, the loop, timers and host calls, with wake-ups by `Notify`), then a committee to decide the way forward, for example a single-owner event loop or a formal state machine for the driver and the queues. Fix the four above as part of that, each with a reproducing test first.

## `@neoc/task` spawn-and-await is 57% slower than its reference, and performance waits until after v0.3.0

- **What:** the module benchmark `@neoc/task/spawn-await-return-value` costs about 2,980 ns per call against a reference of 1,892 (+57%). Its ratio to OpenResty went from 4.13 to about 6.5. Its ratio was above the 1.5x threshold before this too; module ratios are reported, never gated (`ratio_lanes.py`). A script that spawns many short tasks and awaits each one pays the extra time; nothing changes in what it computes.
- **Why it is open:** the user decided "just do functional for now, we'll come back to performance" (2026-12-07). The calibration of the 61 workloads renamed to `@neoc/*` (NEOC-711) and the M4 1.5x gate (NEOC-710) both wait until after v0.3.0.
- **Evidence:**
  - `performance-matrix` calibrate runs of the modules suite on `lute` at c22e3263, on the reference's Intel Xeon 6975P-C runner: 47901622484 (2,986 ns/call) and 47902533606 (2,973). A run on an AMD EPYC 9V45 runner, 47898707563, shows +32% in neoc's cost; its control moved too much for absolute figures. The raw paired reports are on the local branch `lute-pr/35-bench-calibration` (7350af7a).
  - The same runs show no reference moved by the rename alone. Two smaller increases, both already above the reported 1.5x ratio: `@neoc/compile/package-standalone-script` (ratio +27%, control -11%) and `@neoc/io/read-all-56-kib-string` (neoc cost +12 to 15%).
  - The main suspect, not yet measured: PR 21 (3d9f7294), which made the scheduler drive waits through one driver, woke every waiter with `notify_waiters`, and made the step function at install.
- **To pick it up:** build neoc at 104a5d9e (before PR 21), at 3d9f7294 and at the current head. Compare that one workload pairwise, as the tune-neoc-module skill describes, then profile the slower build. Don't run `crates/neocloud/benchmarks/features/accept.py` for `modules` until this regression is fixed or accepted: it replaces the whole snapshot, this workload included, and a row restored by hand breaks the receipt `grade_libraries.py` checks. Then promote every reference from one `main` calibration run. The public journal entry is `_docs/performance/log/2026-12-07-task-spawn-await-regression.md`.

## The lockfile check's remaining edge cases (NEOC-731, PR #115)

- **What:** `scripts/lockfiles.py` checks each out-of-workspace project whose path dependencies name a workspace crate by manifest path. Three cases are left open; none exists in the repository today.
  - **Transitive dependencies:** a project that reaches a workspace crate only through a local helper crate (project → helper → workspace crate) is not found, because `cargo metadata --no-deps` lists direct path dependencies only. Its stale lockfile would pass unnoticed.
  - **Same names at different versions:** a workspace crate and an unrelated local crate with the same name, locked at different versions under separate aliases, are compared as one name. A healthy lockfile could be reported stale.
  - **The probe is not really relative:** the feature runner's `--input` self-check builds its "relative" probe under `TempDir::new_in(".")`, which returns an absolute path. Since f54c3bb9 a failing probe only warns, so no checkout path can block a run.
- **Why it is open:** the user's rule of 2026-12-07 is to park review edges that keep circling when the design is unaffected. PR #111 and its follow-up had four review rounds, from Codex and fd-starscream-bot, and each found a narrower edge.
- **Evidence:** fd-starscream-bot's review of PR #115 at 8b656110 (comments on `scripts/lockfiles.py` lines 58 and 70, and `crates/neoc/tests/features.rs` line 1651), and Codex's reviews of af768a30, 738dcbed and 8b656110.
- **To pick it up:**
  - follow local path manifests transitively, with cycle detection;
  - compare versions through Cargo's locked resolution (`cargo metadata --locked` without `--no-deps`) where a name is ambiguous;
  - run the relative probe in a child process with a controlled working directory.
  Add a CLI-level test for each.
