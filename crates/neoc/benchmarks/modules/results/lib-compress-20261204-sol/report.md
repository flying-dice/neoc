# lib:compress

Original source.

Target. Gzip decode to 118,784 bytes at the exact output limit Guard. Zstd decode of the same 118,784 bytes at the exact output limit

Luau output creation (72), miniz transfer (56) and memcpy/memmove (23) dominated the gzip decode profile.

Use the flate2 BufRead variants for the already-buffered byte slice, removing the redundant wrapper input buffer. Use the same bounded output read loop and preserve exact limits and error mapping.

Top exclusive CPU weights across 194 recorded samples were `luaS_newlstr(lua_State*, char const*, unsigned long)` 37.6%, `miniz_oxide::inflate::core::transfer` 30.3%, `_platform_memmove` 11.0%.

## Paired measurements

- First candidate scored review, +2.98% (5/7), guard +0.13%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | gzip-decode-at-limit | 2,311 | 44.544 | 44.005 | +2.98% |
  | zstd-decode-at-limit | 2,418 | 40.872 | 40.817 | +0.13% |

- First integrated binary scored review, -1.39% (2/7), guard -2.74%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | gzip-decode-at-limit | 1,835 | 50.465 | 53.465 | -1.39% |
  | zstd-decode-at-limit | 2,183 | 49.284 | 49.848 | -2.74% |


The identical-binary control scored stable (gzip-decode-at-limit +1.02%, zstd-decode-at-limit +0.57%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-compress.luau)
