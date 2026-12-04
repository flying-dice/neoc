# lib:regex

Original source.

Target. Collect 256 matches with two named captures each from 2,816 input bytes Guard. Compile the same regex and perform a single match

Dense named capture output is dominated by Lua table operations, string creation and copying. Each named capture additionally looks its group up by name even though enumeration provides the group index.

Use the group indices from the Regex capture-name iterator. Keep the same matched and unmatched fields and byte offsets, and leave shared conversion code untouched.

Top exclusive CPU weights across 174 recorded samples were `[unresolved]` 7.3%, `<mlua::table::Table>::raw_set::<&str, mlua::value::Value>` 6.2%, `lua_replace` 6.0%.

## Paired measurements

- First candidate scored review, +1.62% (4/7), guard -0.53%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | compiled-dense-captures | 248 | 404.189 | 410.161 | +1.62% |
  | one-shot-match | 4,525 | 21.278 | 21.283 | -0.53% |

- First integrated binary scored review, +1.54% (4/7), guard -1.83%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | compiled-dense-captures | 239 | 422.126 | 416.123 | +1.54% |
  | one-shot-match | 4,572 | 25.032 | 25.945 | -1.83% |


The identical-binary control scored stable (compiled-dense-captures +0.30%, one-shot-match +1.29%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

Archived 1 earlier scored control attempt(s).

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [control-attempt1](control-attempt1.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-regex.luau)
