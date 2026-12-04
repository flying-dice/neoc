# lib:base64

Shipped change.

Target. 32,772 standard padded characters into 24,577 bytes Guard. URL-safe unpadded encode of a 32-byte token into 43 characters

The scalar base64 internal_decode frame owned 101 leaf samples, compared with 55 for Luau string creation and 7 for memmove.

Use the pinned base64 crate SIMD engine for padded standard decode where supported. The engine retains the shared scalar error/suffix path and detects CPU features once. The regression checks a binary output and invalid byte offset beyond several SIMD blocks.

Top exclusive CPU weights across 195 recorded samples were `<base64::engine::general_purpose::GeneralPurpose as base64::engine::Engine>::internal_decode` 54.2%, `luaS_newlstr(lua_State*, char const*, unsigned long)` 30.4%, `_platform_memcmp` 4.5%.

## Paired measurements

- First candidate scored keep, +25.58% (7/7), guard -4.34%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-standard-padded | 7,346 | 13.395 | 9.909 | +25.58% |
  | encode-url-safe-no-pad | 242,719 | 0.401 | 0.416 | -4.34% |

- First integrated binary scored keep, +24.34% (7/7), guard -1.92%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | decode-standard-padded | 8,747 | 11.431 | 8.638 | +24.34% |
  | encode-url-safe-no-pad | 260,918 | 0.508 | 0.459 | -1.92% |


The identical-binary control scored stable (decode-standard-padded -0.13%, encode-url-safe-no-pad +1.19%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-base64.luau)
