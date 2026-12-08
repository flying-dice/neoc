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

## `@neoc/task` spawn-and-await is still slower than its reference after one fix; the rest needs a driver change

- **What:** the module benchmark `@neoc/task/spawn-await-return-value` costs about 2,980 ns per call against a reference of 1,892 (+57%), on the hosted reference runner. Its ratio to OpenResty went from 4.13 to about 6.5. Its ratio was above the 1.5x threshold before this too; module ratios are reported, never gated (`ratio_lanes.py`). A script that spawns many short tasks and awaits each one pays the extra time; nothing changes in what it computes. NEOC-711's change takes about 10% off (3,212 to 2,888 ns on a 4-vCPU cloud worker, paired against `main`); the rest is still open.
- **Why it is open:** the user decided "just do functional for now, we'll come back to performance" (2026-12-07). The come-back (NEOC-711) was limited by the coordinator's scope to a small, local fix: no change to the scheduler's design or its turn order. The calibration of the 61 workloads renamed to `@neoc/*` and the M4 1.5x gate (NEOC-710) still wait.
- **Evidence:**
  - `performance-matrix` calibrate runs of the modules suite on `lute` at c22e3263, on the reference's Intel Xeon 6975P-C runner: 47901622484 (2,986 ns/call) and 47902533606 (2,973). A run on an AMD EPYC 9V45 runner, 47898707563, shows +32% in neoc's cost; its control moved too much for absolute figures. The raw paired reports are on the local branch `lute-pr/35-bench-calibration` (7350af7a).
  - The same runs show no reference moved by the rename alone. Two smaller increases, both already above the reported 1.5x ratio: `@neoc/compile/package-standalone-script` (ratio +27%, control -11%) and `@neoc/io/read-all-56-kib-string` (neoc cost +12 to 15%). Both were followed up on 2026-12-07: the read-all growth did not reproduce against the reference's commit on one host, and read-all now costs 28% less (committed head against v0.3.0, paired on macOS; 64% on one Linux VM, from an uncommitted build); packaging's came from the binary growing 11%, and a faster copy waits on the decision to stage the executable and rename it into place (NEOC-711, `_docs/performance/log/2026-12-07-read-all-and-compile-costs.md`).
  - **Culprits (NEOC-711, bisected from 9d631038, where the reference was recorded):** PR 21 (3d9f7294), the first suspect, is not one: its step is within the noise. The cost came in three steps: PR 3 (6166e181, about +210 ns: `spawn` runs the first slice inside the call, as Lute does), PR 4 (089dbb96, about +605 ns, the largest: `spawn` resumes through the driver, with `into_async`, a `ThreadWaker` and a `Managed` record per resume, and `record_host_threads` puts every thread mlua resumes in a weak table, about 140 ns), and PR 10 (497c4a9e, about +265 ns: `Task:await` became a host async function, and its first poll asked `lifecycle::host_resumes`, a Lua call to `coroutine.running`, about 230 ns). PR 12 and the commits up to 104a5d9e added about 200 ns more. The bisect table, profiles and paired reports are in [the results](../benchmarks/modules/results/neoc-task-20261207-spawn-await/report.md).
  - **Fixed (NEOC-711):** `lifecycle::waits_yielding` asks the scheduler's stepping stack (`scheduler::stepped`) before `host_resumes`. The thread the scheduler is resuming is always one the host resumes, so its async calls no longer make the Lua call; the record is asked only where the scheduler resumes no thread. The committed change was paired against `main` (`339b1a2b`) in five comparisons. Four scored `keep`, and the fifth fell one faster pair short. The median reduction was 8.7 to 10.5% (33 of 35 pairs faster), and the guard (`defer-await`) was never slower. `a_call_in_a_thread_the_scheduler_resumes_does_not_ask_the_host_record` fails without it.
- **To pick it up:** the remaining ~1,000 ns over the reference is PR 3's and PR 4's design, and taking it off means a structural change, not done here:
  - let a thread the scheduler resumes skip `record_host_threads` (the stepping stack already says the host resumes it), or record host threads without a Lua table insert per resume;
  - resume a task's first slice without building an `AsyncThread` and a `ThreadWaker` when its body returns at once;
  - drop the `Managed` clone `resume` pushes on the stepping stack.
  Separately, the module-call span (`neoc_vm_core::host::span`) formats two strings and allocates two cache keys on every module call (about 230 ns per spawn-and-await, older than the regression): interning per `Call` would remove it. Measure each change pairwise against `main`, as the tune-neoc-module skill describes. Don't run `crates/neocloud/benchmarks/features/accept.luau` for `modules` until this regression is fixed or accepted: it replaces the whole snapshot, this workload included, and a row restored by hand breaks the receipt `grade_libraries.luau` checks. Then promote every reference from one `main` calibration run. The public journal entries are `_docs/performance/log/2026-12-07-task-spawn-await-regression.md` and `_docs/performance/log/2026-12-07-task-spawn-await-culprits.md`.


## Benchmark tooling that is still Python after the Luau port (NEOC-746)

The benchmark tooling runs as Luau on the pinned Lute (`scripts/lute.sh run ...`, with `crates/neoc/benchmarks/lib/pylib.luau` supplying the json, statistics, hashing, subprocess and argparse behaviour the scripts took from Python's standard library). Six Python files stay, each because Lute v1.0.0 cannot do the job or the file does not run under Lute:

- **`crates/neoc/benchmarks/openresty/generate_inputs.py`** runs while the OpenResty image builds. It needs libzstd through `ctypes` (no FFI or zstd in Lute) and the image has no Lute.
- **`crates/neoc/benchmarks/openresty/upstream.py`** is the HTTP and WebSocket peer that runs in a compose service of that image, which has Python and no Lute. Lute has no raw socket server.
- **`crates/neocloud/benchmarks/features/platform/measure.py`** is the compose `measure` service's entrypoint, in an image with Python only. `measure.luau` beside it carries the same `valid_report`, `grade` and `medians`; the two must stay in step, so `platform/test_measure.py` keeps testing the Python copy (its three `measure` cases) and `test_measure.luau` tests the Luau twin and the grader.
- **`crates/neocloud/benchmarks/features/feature_receipts.py`** is the pytest plugin of the one lane that is still pytest, `neocloud-ui` (the console's Playwright suite in `spec/neocloud/ui`, which the spec port left on pytest). It goes with that suite.
- **`crates/neocloud/benchmarks/diagnostics/verify.py`** needs `neocloud.helpers.Node` from the spec's Python tree and a `ThreadingHTTPServer` as a slow upstream.
- `crates/neoc/benchmarks/modules/results/io-compile-20261207-cloud/paired.py` is an archived result, left as recorded.

**`bench.luau` runs the spec through the Luau runner** (`--receipts`, `--ids-file`; `validate` reads tests and criteria through `features/spec-items.luau`, run from a temporary copy of `spec/`). Only the `neocloud-ui` lane is pytest, collected by reading its story markers and run under `feature_receipts.py`, so `performance-matrix.yml` keeps `setup-python` for that lane alone. The accepted references that named pytest node ids were renamed through `spec/pytest-ids.json` by `features/migrate_spec_ids.luau`, which re-seals each lane's receipt (`id_migration`) and verifies the rename; the raw trials are as accepted. `references/coverage.csv` is a reference and is left as accepted: it holds the old ids and predates other feature changes, so it needs promoting from a `main` calibration run (the performance-baseline procedure); until then the matrix workflow compares it through `features/coverage_check.luau`, which warns instead of failing.

Also recorded: Lute's `process.run` has no timeout, so the per-command limits Python set (30, 90, 120 and 300 s) are gone from `cli_cases`, `verify_cli`, `paired` and `modules/run`; and a control report taken with the Python `modules/run` does not match the Luau `host_info` (its `os` field is `uname`'s), so take a fresh control before the first comparison.

  Separately, the module-call span (`neoc_vm_core::host::span`) formats two strings and allocates two cache keys on every module call (about 230 ns per spawn-and-await, older than the regression): interning per `Call` would remove it. Measure each change pairwise against `main`, as the tune-neoc-module skill describes. Don't run `crates/neocloud/benchmarks/features/accept.py` for `modules` until this regression is fixed or accepted: it replaces the whole snapshot, this workload included, and a row restored by hand breaks the receipt `grade_libraries.py` checks. Then promote every reference from one `main` calibration run. The public journal entries are `_docs/performance/log/2026-12-07-task-spawn-await-regression.md` and `_docs/performance/log/2026-12-07-task-spawn-await-culprits.md`.

## The console's browser specs are still Python (Playwright)

- **What:** `spec/neocloud/ui` (about 20 files, the console's GUI specs) stays pytest + Playwright while the rest of `spec/` is Luau on Lute v1.0.0 (NEOC-747). The Python they need stays too: `spec/conftest.py`, `spec/harness/*.py`, `spec/neocloud/helpers.py`, `dockernode.py`, `conftest.py` and `spec/requirements.txt`, and the Spec workflow still installs Python for that one step. `crates/neocloud/benchmarks/features/bench.py` and the performance matrix also drive pytest over `spec/`; they need the same follow-up.
- **Why it is open:** story 030 makes repository tooling Luau, but Lute has no browser driver: nothing in `@lute/*`, `@std/*` or `@batteries/*` speaks the DevTools protocol or WebDriver, and the suites need clicking, waiting on `data-testid` selectors and screenshots.
- **Evidence:** the port in NEOC-747 (branch `tooling/747-specs-luau`); `spec/neocloud/ui/README.md`.
- **To pick it up:** write a WebDriver client over `@lute/net` (W3C WebDriver is plain HTTP + JSON, so `net.client.request` covers it; `curl` through `proc.run`, as `spec/neocloud/helpers.luau` does, avoids Lute's redirect-following and missing timeouts): sessions (`POST /session`, headless Chrome through `chromedriver` or `geckodriver`), element lookup by `[data-testid=...]` (`POST /session/:id/element`), click, send keys, text, attribute, an explicit-wait helper that polls like Playwright's `expect`, screenshots, and a viewport setter. It would also need a way to start and stop the driver process (`proc.spawn`, which exists). Then port `ui/` file by file with the same `spec.test` harness and retire the Python.

**The Luau feature lanes need fresh calibrations from a `main` run (NEOC-746).** A Luau receipt times a test's whole run (fixture setup and cleanup included) where the accepted pytest values are the call phase alone, and the shutdown spec moved from criterion 6 to 7, so the references renamed through `spec/pytest-ids.json` (`neoc`, `neoc-host`, `neocloud-api`, `neocloud-embedded`, `neocloud-offline`, `embedding`) cannot be graded against Luau rounds. `bench.luau run --baseline` reports "reference predates the Luau spec port: recalibrate" for them (an `id_migration` receipt, or pytest node ids in the snapshot) and grades nothing until each lane is promoted again with `accept.luau` from a `main` calibration. The `neocloud-ui` lane is still pytest and still compares with its reference.
