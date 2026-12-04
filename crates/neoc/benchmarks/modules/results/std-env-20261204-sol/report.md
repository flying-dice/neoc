# std:env

Shipped change.

Enumerate the current process environment and check PATH against a separately queried snapshot value. Guard one direct PATH lookup. The inherited variable count is host-dependent.

CPU leaves included 19 Lua string creations and 18 Lua table key insertions; inspecting mlua-ir showed its generic map conversion starts with an empty table.

Pass the existing sorted environment snapshot through mlua's capacity-aware bulk table construction. Keep the schema, live reads and rejection of non-Unicode entries.

Top exclusive CPU weights across 186 recorded samples were `[unresolved]` 15.9%, `newkey_DEPRECATED(lua_State*, LuaTable*, lua_TValue const*)` 10.7%, `luaS_newlstr(lua_State*, char const*, unsigned long)` 10.4%.

## Paired measurements

- First candidate scored keep, +38.30% (7/7), guard -1.93%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | list-process-environment | 5,164 | 18.534 | 11.349 | +38.30% |
  | lookup-path-variable | 153,605 | 0.685 | 0.694 | -1.93% |

- First integrated binary scored keep, +37.53% (7/7), guard -0.48%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | list-process-environment | 5,196 | 21.154 | 13.324 | +37.53% |
  | lookup-path-variable | 144,199 | 0.741 | 0.745 | -0.48% |


The identical-binary control scored stable (list-process-environment +0.40%, lookup-path-variable -3.48%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-env.luau)
