# std:collections

Shipped change.

Read one cached object with 32 user records and nested tag arrays. The guard alternates a scalar replacement and confirms the read agrees. Setup checks nested copy isolation, absent/nil values and a failed replacement.

On the active Tokio worker, 32 of 178 CPU samples had Map::get recursively cloning JSON entries, and 126 of 178 had the serde-to-Lua table converter on the stack.

Share immutable JSON arrays and objects across the internal lookup boundary while preserving fresh Lua return tables; keep scalars inline and serialize outside the map lock.

Top exclusive CPU weights across 188 recorded samples were `[unresolved]` 19.4%, `<mlua::state::raw::RawLua>::push_value` 6.6%, `lua_replace` 6.0%.

## Paired measurements

- First candidate scored keep, +24.87% (7/7), guard +0.66%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | get-nested-map-value | 4,130 | 29.077 | 21.986 | +24.87% |
  | replace-scalar-map-value | 133,916 | 0.820 | 0.847 | +0.66% |

- First integrated binary scored keep, +26.34% (7/7), guard -2.39%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | get-nested-map-value | 4,080 | 24.654 | 18.148 | +26.34% |
  | replace-scalar-map-value | 119,274 | 0.815 | 0.866 | -2.39% |


The identical-binary control scored stable (get-nested-map-value -0.29%, replace-scalar-map-value +0.38%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-collections.luau)
