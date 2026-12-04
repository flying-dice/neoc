# lib:diff

Shipped change.

Target. Apply a four-piece change list to a 14,346-byte original Guard. Parse and apply a one-hunk unified patch to a two-line original

Luau string creation (42), memory moves (29), UTF-8 validation (13) and comparison (8) dominate. The wrapper reconstructs an entire temporary copy of the original before it checks equality.

Check the kept change slices in order against the existing original, avoiding that temporary string. Preserve full expected and reconstructed lengths on mismatch.

Top exclusive CPU weights across 178 recorded samples were `luaS_newlstr(lua_State*, char const*, unsigned long)` 23.9%, `_platform_memmove` 16.2%, `[unresolved]` 12.3%.

## Paired measurements

- First candidate scored keep, +8.89% (6/7), guard +0.49%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | apply-change-list | 12,323 | 8.144 | 7.419 | +8.89% |
  | apply-unified-patch | 126,004 | 0.802 | 0.799 | +0.49% |

- First integrated binary scored keep, +12.28% (7/7), guard -4.23%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | apply-change-list | 10,766 | 17.709 | 13.806 | +12.28% |
  | apply-unified-patch | 58,988 | 1.310 | 1.375 | -4.23% |


The identical-binary control scored stable (apply-change-list -2.84%, apply-unified-patch +0.07%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-diff.luau)
