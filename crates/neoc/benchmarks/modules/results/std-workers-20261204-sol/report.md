# std:workers

Original source.

Acquire the process-wide shutdown signal; guard polls an unfired signal. Actual firing is terminal for the process and remains in lifecycle tests.

Generic timing and bridge calls dominate the acquire-only target, with no costly signal implementation frame.

Retain the shared shutdown handle and atomic poll semantics.

Top exclusive CPU weights across 155 recorded samples were `[unresolved]` 36.3%, `mach_absolute_time` 10.3%, `_platform_memmove` 6.5%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -1.31% (1/7), guard +0.18%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | acquire-shutdown-signal | 284,262 | 0.345 | 0.362 | -1.31% |
  | poll-unfired-shutdown-signal | 371,037 | 0.261 | 0.263 | +0.18% |


The identical-binary control scored stable (acquire-shutdown-signal -2.89%, poll-unfired-shutdown-signal -3.89%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-workers.luau)
