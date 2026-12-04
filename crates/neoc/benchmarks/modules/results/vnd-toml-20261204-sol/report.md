# vnd:toml

Shipped change.

Decode an array of 96 TOML tables with scalars and nested arrays. Guard checks local date/time text and a Unicode key. A new crate regression checks nonfinite values at the root, in a nested table, and as an array hole.

The parser lexer accounted for 12 CPU leaves and the module's full parsed-TOML-to-JSON copy another seven, with associated map traversal and Lua allocation.

Serialize parsed TOML values directly through the existing Lua serde options instead of constructing a full JSON tree first. Preserve per-key serialization depth, temporal text, and nil for nonfinite values.

Top exclusive CPU weights across 200 recorded samples were `[unresolved]` 12.9%, `<toml_parser::lexer::Lexer as core::iter::traits::iterator::Iterator>::next` 7.5%, `luaS_newlstr(lua_State*, char const*, unsigned long)` 5.5%.

## Paired measurements

- First candidate scored keep, +12.38% (7/7), guard +13.83%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-array-of-tables | 680 | 156.358 | 138.232 | +12.38% |
  | decode-temporal-values | 51,222 | 2.085 | 1.823 | +13.83% |

- First integrated binary scored keep, +11.02% (6/7), guard +13.34%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-array-of-tables | 653 | 152.507 | 135.773 | +11.02% |
  | decode-temporal-values | 48,641 | 2.069 | 1.793 | +13.34% |


The identical-binary control scored stable (decode-array-of-tables -0.17%, decode-temporal-values +0.52%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-toml.luau)
