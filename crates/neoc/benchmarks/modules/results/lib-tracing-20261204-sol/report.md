# lib:tracing

Original source.

Create a span and scope a callback returning a known object. Guard records against an ended span. The runner disables trace exports.

With exports disabled, samples are spread across timing, Lua iteration and field conversion; there are no recorded export or sink costs.

Retain tracing behavior. Skipping argument conversion ahead of the filter would lose existing error validation, and enabling exports would be a separate workload.

Top exclusive CPU weights across 206 recorded samples were `[unresolved]` 30.0%, `mach_absolute_time` 6.3%, `lua_xpush` 5.2%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -3.24% (3/7), guard +1.22%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | new-span-and-scope-callback | 46,677 | 2.576 | 2.580 | -3.24% |
  | record-on-ended-span | 505,997 | 0.197 | 0.195 | +1.22% |


The identical-binary control scored stable (new-span-and-scope-callback +2.18%, record-on-ended-span +2.71%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-tracing.luau)
