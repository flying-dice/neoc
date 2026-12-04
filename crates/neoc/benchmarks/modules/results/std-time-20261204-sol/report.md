# std:time

Original source.

Parse one concatenated six-unit duration and check an exact nanosecond result. Guard adds two prebuilt millisecond durations.

The duration parser accounted for seven named CPU leaves; host timing, Luau execution, conversion and generic bridge costs dominate the rest of the sample.

Retain the parser; the required unit and overflow validation is not a dominant enough module-local cost for a speculative rewrite.

Top exclusive CPU weights across 193 recorded samples were `[unresolved]` 25.5%, `mach_absolute_time` 13.7%, `luau_execute<false>(lua_State*)` 10.2%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -1.42% (2/7), guard +0.31%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | parse-six-duration-units | 124,717 | 0.757 | 0.769 | -1.42% |
  | add-millisecond-durations | 167,383 | 0.688 | 0.661 | +0.31% |


The identical-binary control scored stable (parse-six-duration-units +1.29%, add-millisecond-durations -0.42%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-time.luau)
