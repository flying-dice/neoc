# lib:chrono

Original source.

Target. Format one named-IANA-zone date-time with numeric offset Guard. Parse a leap-day civil date and verify ordinal 60

Jiff formatting accounted for 12 printer and 3 format_with_config samples. Its initial capacity equals the format length, even when fields like month and offset expand.

Call the same Jiff formatter with a 32-byte minimum buffer capacity. Retain error propagation and avoid changing formatting directives or time-zone arithmetic.

Top exclusive CPU weights across 203 recorded samples were `[unresolved]` 34.2%, `luau_execute<false>(lua_State*)` 10.8%, `<jiff::fmt::strtime::printer::Formatter>::format::{closure#0}` 6.3%.

## Paired measurements

- First candidate scored review, +2.97% (5/7), guard -2.17%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | zoned-date-time-format | 187,259 | 0.532 | 0.516 | +2.97% |
  | leap-day-parse | 198,883 | 0.468 | 0.475 | -2.17% |

- First integrated binary scored review, -1.01% (3/7), guard +0.41%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | zoned-date-time-format | 166,027 | 0.581 | 0.610 | -1.01% |
  | leap-day-parse | 187,545 | 0.631 | 0.623 | +0.41% |


The identical-binary control scored stable (zoned-date-time-format -1.08%, leap-day-parse -2.28%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-chrono.luau)
