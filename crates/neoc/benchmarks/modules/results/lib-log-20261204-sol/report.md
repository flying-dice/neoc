# lib:log

Original source.

Log an INFO event with 25 fields on a logger at off level and check the no-value return. Guard derives a child logger. This captures the filtered path, not sink output.

CPU samples for a filtered call include mlua raw table iteration, UTF-8 validation and collecting/sorting typed field pairs before the log level filter.

Retain the strict field conversion. Returning early ahead of validation would accept malformed calls currently rejected, and removing conversion safely requires a shared binding-level validation design.

Top exclusive CPU weights across 186 recorded samples were `[unresolved]` 31.9%, `core::str::converts::from_utf8` 6.3%, `lua_xpush` 5.9%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +2.06% (5/7), guard -4.62%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | filter-info-with-25-fields | 19,701 | 5.591 | 5.134 | +2.06% |
  | create-child-logger | 86,166 | 1.184 | 1.206 | -4.62% |


The identical-binary control scored stable (filter-info-with-25-fields -2.33%, create-child-logger +0.58%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-log.luau)
