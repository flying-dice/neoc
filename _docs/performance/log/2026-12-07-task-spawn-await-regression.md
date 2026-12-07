# 2026-12-07 · `@neoc/task` spawn-and-await costs 57% more than its reference

A script that spawns a short task and awaits its result now pays about 2.98 µs per spawn-and-await on the hosted runner, against 1.89 µs when the reference was recorded. What the script computes is unchanged; only the time per call grew. Performance work waits until after v0.3.0, so v0.3.0 ships with this cost.

## Conditions

- The `performance-matrix` workflow's calibrate mode, modules suite, on `lute` at `c22e3263`, on the GitHub-hosted runner the reference was recorded on (Intel Xeon 6975P-C). Each workload is paired with its OpenResty control in the same job.
- Runs [47901622484](https://github.com/flying-dice/neoc/actions/runs/47901622484) and [47902533606](https://github.com/flying-dice/neoc/actions/runs/47902533606). A third, [47898707563](https://github.com/flying-dice/neoc/actions/runs/47898707563), landed on an AMD EPYC 9V45 runner: there neoc's cost rose 32%, but the control moved too much for an absolute comparison.
- This compares neoc with its own earlier reference on the same hosted workload. neoc against Lute for `task` scheduling is still not measured.

## Observation

| Workload | Reference | Run 1 | Run 2 |
| --- | ---: | ---: | ---: |
| `@neoc/task/spawn-await-return-value`, ns per call | 1,892 | 2,986 | 2,973 |
| The same, ratio to OpenResty | 4.13 | 6.51 | 6.64 |

The same runs moved no other workload because of the rename of `std:*` and `lib:*` to `@neoc/*`. Two others grew less: `@neoc/compile/package-standalone-script` (ratio +27%, with the control 11% faster) and `@neoc/io/read-all-56-kib-string` (neoc 12 to 15% slower). Both were followed up the same day ([journal](2026-12-07-read-all-and-compile-costs.md)). Module ratios to OpenResty are reported, not gated.

## Consequence

- A script that spawns and awaits many short tasks spends more time in the scheduler than it did. Batch the work into fewer tasks where that matters.
- The main suspect is the change that made `task.wait` follow Lute's turn order through a single scheduler driver; it has not been measured yet. The steps to pick this up are in neoc's revisit log.

**Later finding (same day):** the suspect named above is not the cause; three earlier changes to how tasks run are, and one part of the cost is removed (about 10%). See [where the cost came from](2026-12-07-task-spawn-await-culprits.md).
