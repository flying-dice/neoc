# @neoc/task: the spawn-and-await regression (NEOC-711)

`@neoc/task/spawn-await-return-value` costs about 2,980 ns per call on the hosted reference runner, against a reference of 1,892. This run finds the commits that added the cost, profiles it, and removes the one part that a small, local change can remove.

## Where the cost came from

Each column is one profiling snapshot of `neoc` (`run.py build`, Rust 1.100.0, same worker, same flags). The table shows the median of 7 interleaved rounds of 200,000 spawn-and-awaits, with the order rotated each round. Snapshots before PR 17 run the same fixture under its old names (`std:task`, `std:time`); snapshots before PR 11 take the script's arguments after `--`.

| Snapshot | ns per spawn-and-await | Step |
| --- | ---: | ---: |
| `9d631038`, where the reference was recorded | 1,968 | |
| `b75cda2e`, PR 1 | 1,949 | ≈ 0 |
| `1d281709`, PR 2 | 1,966 | ≈ 0 |
| `6166e181`, PR 3: process, io and time; run like Lute | 2,177 | **+211** |
| `089dbb96`, PR 4: task on tokio, Lute's FIFO | 2,782 | **+605** |
| `e83aad35`, PR 6 | 2,820 | +38 (noise) |
| `497c4a9e`, PR 10: every built-in async function is made by neoc's host | 3,085 | **+265** |
| `3d9871d8`, PR 12: scheduler and io follow-ups | 3,187 | +102 |
| `41dec055`, PR 11; `ee9adaa2`, PR 17 | 3,152; 3,161 | ≈ 0 |
| `104a5d9e`, the parent of PR 21 | 3,264 | +100 |
| `3d9f7294`, PR 21: the scheduler drives waits | 3,286 | +22 (noise) |
| `339b1a2b`, `main` (v0.3.0) | 3,212 | |
| `main` with this change | 2,888 | **−10.1 %** |

PR 21, the suspect named in the revisit log, is not the cause: its step is within the noise. The cost came in three main steps:

- **PR 3 (about +210 ns).** `spawn` runs the task's first slice inside the call, through a panic-guarded `Thread::resume`, as Lute does. This cost comes with that behaviour.
- **PR 4 (about +605 ns).** This is the largest step. `spawn` resumes the task through the scheduler's driver (`resume`, then `poll_once`, `Thread::into_async` and `poll_next`), with a `ThreadWaker` and a `Managed` record per resume. The engine's thread event callback (`record_host_threads`) inserts each thread mlua resumes into a weak table, about 140 ns per spawn. A host call's `leaf` asks `scheduler::nested` on its first poll. These are the costs of PR 4's driver design.
- **PR 10 (about +265 ns).** `Task:await` became a host async function (`lifecycle::async_function`), so its first poll also asks `lifecycle::host_resumes`: a Lua call to `coroutine.running` and a weak-table lookup. That costs about 230 ns of PR 10's 265 (dwarf profile of `497c4a9e`).

## Profile of `main`

`perf record -e cpu-clock --call-graph dwarf`, 400,000 spawn-and-awaits, inclusive weight converted to ns per call (3,340 ns in total):

- `task.spawn` takes about 1,180 ns:
  - `scheduler::resume` 746 ns, of which `AsyncThread::poll_next` 330 ns (the task's body included), `record_host_threads` 143 ns, `Managed` clone and drop 87 ns, and `into_async` 67 ns;
  - `admit` 386 ns, of which `create_thread` 158 ns.
- `Task:await` takes about 1,135 ns, of which `lifecycle::host_resumes` 247 ns, `neoc_vm_core::host::span` 232 ns (two `format!` calls, two key `to_owned` calls and a mutex per module call; the same at `9d631038`, so not part of the regression) and `scheduler::nested` 124 ns.

**The hot spot this change removes:** `lifecycle::waits_yielding` asked `host_resumes` on the first poll of every async host call. The thread the scheduler is resuming now is always one the host resumes, so the scheduler's stepping stack answers instead (`scheduler::stepped`, one lock). The record is asked only when the scheduler is resuming no thread, that is, in an engine the embedder drives.

## Paired measurements

### On the committed change

Baseline `339b1a2b` (`main` when this branched, and the change's parent). Candidate `33e82ca2`, the committed change, built by `run.py build` from a clean worktree at that commit with the same toolchain (Rust 1.100.0) and profile; `run.py` checks that the settings match. Host: Intel Xeon @ 2.30 GHz, 4 vCPUs, a shared cloud VM. The settings were a 100 ms calibration target and a cap of 1,000,000 iterations per sample, with no additional grants. All five attempts used one fresh identical-binary control of the baseline on this host, which scored stable (spawn-await −1.10 %, defer-await +1.61 %; [control](committed-head/control.json)).

| Attempt | Decision | spawn-await: baseline → candidate µs/call (median) | Median paired reduction | Faster pairs | Guard (defer-await) |
| --- | --- | ---: | ---: | ---: | ---: |
| [1](committed-head/comparison-1.json) | keep | 3.308 → 2.923 | +10.09 % | 7/7 | +1.52 % |
| [2](committed-head/comparison-2.json) | keep | 3.171 → 2.841 | +10.53 % | 7/7 | +8.73 % |
| [3](committed-head/comparison-3.json) | review | 3.208 → 2.874 | +9.33 % | 5/7 | +4.10 % |
| [4](committed-head/comparison-4.json) | keep | 3.311 → 2.978 | +8.70 % | 7/7 | +1.72 % |
| [5](committed-head/comparison-5.json) | keep | 3.292 → 2.978 | +9.06 % | 7/7 | +5.86 % |

Four of five attempts scored `keep`. Attempt 3 is `review` only because two pairs were slower (6 of 7 faster are needed). In each of those two pairs the candidate's sample held a spike: 116.7 and 113.3 ms, against 85 to 86 ms in its other pairs. In all, 33 of 35 pairs were faster, the median reduction was 8.7 to 10.5 % in every attempt, and the guard was never slower.

### First runs, from the working tree

These came before the change was committed, so the candidate was built from the working tree on `339b1a2b`; its `build.json` names the diff's digest. The source is the same as `33e82ca2`'s. The settings and host match the runs above. The identical-binary control scored stable (spawn-await +0.53 %, defer-await +2.11 %).

| Attempt | Decision | spawn-await: baseline → candidate µs/call (median) | Median paired reduction | Faster pairs | Guard (defer-await) |
| --- | --- | ---: | ---: | ---: | ---: |
| [1](comparison.json) | review | 3.326 → 2.991 | +10.29 % | 5/7 | +1.22 % |
| [2](comparison-2.json) | keep | 3.366 → 3.007 | +10.91 % | 7/7 | +5.12 % |
| [3](comparison-3.json) | review | 3.315 → 3.008 | +10.29 % | 5/7 | −2.35 % |

Every pair in which the candidate was slower held a 3.4 to 4.7 µs spike on one side; the host is shared. In all, 17 of 21 pairs were faster, the median reduction was 10.3 to 10.9 % in each attempt, and no guard median was more than 5 % slower.

## Tests

- `cargo test -p neoc-vm-core`: 266 tests pass. `cargo clippy -p neoc-vm-core --all-targets -- -D warnings` is clean.
- `a_call_in_a_thread_the_scheduler_resumes_does_not_ask_the_host_record` fails before the change (4 asks, one per `await`) and passes after.
- Unit line coverage of the changed functions is 100 %: `scheduler.rs` 1,044 of 1,044 lines, and every changed line of `lifecycle.rs`.
- Features: Lute's `task` features (47 scenarios), stories 001 and 024 (21 scenarios).
- Other suites: the `scheduler` tests in `neoc-vm`'s `it` suite (35), `neoc-vm-lute-task` (21) and `neoc-vm-std` `task::` (9).
- Under load (a `yes` per core):
  - 200 runs of the `scheduler` and `lifecycle` tests: no failures.
  - 720 whole-crate runs in 8 parallel loops: no failures except `package::tests::closing_the_thread_that_loads_a_module_wakes_its_waiters_and_lets_it_load_again`, which orders on a `pause(10)` and fails as often on unmodified `main` (3 of 400 runs each, and 0 of 960 each when run alone).

## Not measured

The Docker daemon does not run on this worker, so the Docker-based reference comparisons (Lute, and the hosted reference runner's image) were not run. Every number above comes from neoc's own builds. The hosted ratio will be known once the reference runner measures this change.

## What remains, and why it is not in this change

The remaining ~1,000 ns over the reference is PR 3's and PR 4's design: the first slice runs inside `spawn` through the driver (`into_async`, a waker per resume, the `Managed` record), and every resume is recorded for `host_resumes`. Removing them means changing how the driver resumes a thread or how host-resumed threads are known, which this change does not attempt. The module-call span's per-call `format!` and key allocations (about 230 ns per spawn-and-await, older than the regression) could be interned per `Call`.
