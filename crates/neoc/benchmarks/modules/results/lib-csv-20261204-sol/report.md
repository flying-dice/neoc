# lib:csv

Original source.

Target. 512 quoted CSV data rows with a numeric and boolean column, 9,743 input bytes Guard. Parse one row containing a quoted delimiter, doubled quote, and embedded newline

The profile principally visits Lua table construction (14 for push_value plus resize/raw_set) and csv_core read_record (10). Boolean coercion in that record path allocates a lowercase string for every row.

Compare boolean literals without allocating, preserving ASCII case-insensitivity, numeric flags, and typed refusal on invalid fields.

Top exclusive CPU weights across 216 recorded samples were `[unresolved]` 22.0%, `<mlua::state::raw::RawLua>::push_value` 5.0%, `<csv_core::reader::Reader>::read_record` 4.9%.

## Paired measurements

- First candidate scored review, +1.52% (6/7), guard +3.09%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | typed-records | 313 | 340.213 | 333.365 | +1.52% |
  | quoted-fields | 9,581 | 10.107 | 9.652 | +3.09% |

- First integrated binary scored review, -2.98% (2/7), guard +0.33%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | typed-records | 291 | 430.115 | 436.196 | -2.98% |
  | quoted-fields | 8,197 | 11.387 | 11.381 | +0.33% |


The identical-binary control scored stable (typed-records +0.15%, quoted-fields +3.58%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-csv.luau)
