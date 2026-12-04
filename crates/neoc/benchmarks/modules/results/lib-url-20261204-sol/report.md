# lib:url

Shipped change.

Target. 49,152 unescaped UTF-8 bytes Guard. 55,296 encoded bytes with dense escaped UTF-8 and preserved plus signs

PercentDecode.if_any owned 116 leaf samples on the unescaped input. Luau string creation accounted for 39.

Use the standard byte slice search to return the already-owned UTF-8 input unchanged when it contains no escapes. Keep existing decoding and error semantics for percent escapes and return the original on a borrowed result.

Top exclusive CPU weights across 189 recorded samples were `<percent_encoding::PercentDecode>::if_any` 65.4%, `luaS_newlstr(lua_State*, char const*, unsigned long)` 20.1%, `_platform_memmove` 4.4%.

## Paired measurements

- First candidate scored keep, +68.42% (7/7), guard -0.08%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | percent-decode-unescaped | 2,594 | 37.523 | 11.726 | +68.42% |
  | percent-decode-escaped | 2,040 | 52.279 | 52.872 | -0.08% |

- First integrated binary scored keep, +68.31% (7/7), guard +1.04%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | percent-decode-unescaped | 2,602 | 37.171 | 11.785 | +68.31% |
  | percent-decode-escaped | 2,040 | 52.284 | 51.474 | +1.04% |


The identical-binary control scored stable (percent-decode-unescaped -0.38%, percent-decode-escaped -2.22%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-url.luau)
