# std:task

Original source.

Spawn a two-argument callback and await its result. Guard checks the deferred callback path. Setup validates observable cancellation.

Samples were distributed across host timing, Luau execution, tracing span bookkeeping, GC and userdata/callback plumbing.

Retain task scheduling and its execution-order guarantees. The profile does not isolate a removable, task-specific bottleneck.

Top exclusive CPU weights across 180 recorded samples were `[unresolved]` 19.2%, `mach_absolute_time` 10.5%, `luau_execute<false>(lua_State*)` 6.6%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +4.47% (4/7), guard +0.85%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | spawn-await-return-value | 63,310 | 2.682 | 2.820 | +4.47% |
  | defer-await-return-value | 13,252 | 5.918 | 5.998 | +0.85% |


The identical-binary control scored stable (spawn-await-return-value -0.84%, defer-await-return-value +0.18%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-task.luau)
