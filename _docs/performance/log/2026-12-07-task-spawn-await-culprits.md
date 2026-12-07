# 2026-12-07 · Where `@neoc/task`'s spawn-and-await cost came from, and a 10% fix

[The earlier entry](2026-12-07-task-spawn-await-regression.md) found that a spawn-and-await costs 57% more than its reference, and named the change that made `task.wait` follow Lute's turn order as the main suspect. A bisect shows that change is not the cause. The cost came with three earlier changes to how tasks run. One part of it is now removed: a spawn-and-await takes about 10% less time than in v0.3.0.

## Conditions

- One workload, `@neoc/task/spawn-await-return-value` (`task.spawn(add, 11, 31):await()`), from the module benchmark (`crates/neoc/benchmarks/modules`).
- Profiling builds of neoc at each step since the reference's commit, `9d631038`, on one 4-vCPU cloud worker (Intel Xeon @ 2.30 GHz). The builds ran interleaved, 7 rounds of 200,000 calls, with the order rotated each round.
- The fix was measured with the benchmark's paired runner against v0.3.0 (`339b1a2b`), after an identical-binary control that scored stable.
- These are this worker's numbers, not the hosted reference runner's. On this worker the reference's commit costs 1,968 ns per call.

## Observation

| neoc at | ns per spawn-and-await |
| --- | ---: |
| `9d631038`, the reference | 1,968 |
| the change that runs a spawned task's first slice inside `spawn`, as Lute does | 2,177 |
| the change that put tasks on Lute's FIFO scheduler | 2,782 |
| the change that made every built-in async function a host function | 3,085 |
| the change that made `task.wait` follow Lute's turn order | 3,286 (within the noise of the step before it) |
| v0.3.0 | 3,212 |
| v0.3.0 with the fix | 2,888 |

The fix: an `await`, or any async call, made in a thread the scheduler is resuming asked a per-engine record (a Lua call) whether the host resumes that thread. The answer is always yes, and the scheduler already knows it, so the record is no longer asked there. The committed change was paired against v0.3.0 in five comparisons. Four scored `keep`, and the fifth fell one faster pair short. The median reduction was 8.7 to 10.5% in each, and 33 of 35 pairs were faster. The `defer`-and-await workload was never slower. What tasks compute, and the order in which they run, are unchanged.

## Consequence

- A script that spawns and awaits many short tasks gets back about a tenth of the time it lost; the rest is still there (about 1 µs per spawn-and-await on this worker). Batching work into fewer tasks still helps where it matters.
- The rest is the cost of running each task's first slice through the scheduler's driver and of recording every thread the host resumes. Removing it means changing the driver, which this fix does not do.
- The hosted reference is not re-measured yet; expect this workload's ratio to improve by about the same tenth when it is.

Evidence: [the bisect, the profiles and the paired reports](../../../crates/neoc/benchmarks/modules/results/neoc-task-20261207-spawn-await/report.md).
