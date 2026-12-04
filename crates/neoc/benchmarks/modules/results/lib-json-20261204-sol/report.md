# lib:json

Original source.

Target. Look up a scalar along a six-segment path with object keys and array indices Guard. Convert a live nested container into a plain Luau table and verify the same scalar

Capturing the Luau path list accounted for 20 leaf samples across the iterator and list conversion, plus 7 memmove and 3 Vec growth samples.

Reserve the resulting owned path once when combining handle and argument segments. Keep index validation order and the existing live-handle behavior.

Top exclusive CPU weights across 187 recorded samples were `[unresolved]` 29.7%, `<mlua::table::TablePairs<mlua::value::Value, mlua::value::Value> as core::iter::traits::iterator::Iterator>::next` 7.6%, `mach_absolute_time` 5.9%.

## Paired measurements

- First candidate scored review, +1.81% (6/7), guard +0.49%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | nested-path-scalar | 90,756 | 1.085 | 1.056 | +1.81% |
  | live-container-to-table | 111,293 | 0.939 | 0.937 | +0.49% |

- First integrated binary scored review, -0.02% (3/7), guard -1.87%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | nested-path-scalar | 84,164 | 1.364 | 1.331 | -0.02% |
  | live-container-to-table | 83,851 | 1.166 | 1.218 | -1.87% |


The identical-binary control scored stable (nested-path-scalar -0.18%, live-container-to-table +1.34%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-json.luau)
