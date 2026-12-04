# std:thread

Original source.

Spawn a worker from one inline source, pass a one-field table, and await its returned table. Guard reads available parallelism. No shared contention claim.

Stalls are visible across worker threads; active samples include Luau function loading, Lua string creation, allocations and GC on worker VM creation.

Retain worker isolation and per-worker initialization. The one-job lifecycle does not warrant reusing mutable worker VM state or changing permission setup.

Top exclusive CPU weights across 448 recorded samples were `[unresolved]` 11.3%, `<core::hash::sip::Hasher<core::hash::sip::Sip13Rounds> as core::hash::Hasher>::write` 7.3%, `luau_load::LoadContext::run(lua_State*, void*)` 4.3%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.05% (4/7), guard +4.18%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | spawn-await-worker | 475 | 205.237 | 204.348 | +0.05% |
  | available-parallelism | 171,750 | 0.570 | 0.546 | +4.18% |


The identical-binary control scored stable (spawn-await-worker +0.79%, available-parallelism +0.63%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-thread.luau)
