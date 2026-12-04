# lib:mime

Original source.

Target. Look up text/html in a two-item caller preference map Guard. Detect the MIME type of a PNG path

The preferred-extension workload includes 8 memmove and 5 allocator samples. The binding owns the preference map but clones a matching value before immediately dropping the map.

Take the selected extension out of the owned map. Keep canonical fallback, unrecognized types and explicit user preference behavior.

Top exclusive CPU weights across 195 recorded samples were `[unresolved]` 37.4%, `mach_absolute_time` 12.0%, `_platform_memmove` 4.2%.

## Paired measurements

- First candidate scored review, -2.05% (2/7), guard -3.40%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | preferred-extension | 111,936 | 0.964 | 0.992 | -2.05% |
  | detect-by-path | 235,215 | 0.419 | 0.446 | -3.40% |

- First integrated binary scored review, +0.97% (4/7), guard -2.69%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | preferred-extension | 102,869 | 1.019 | 1.045 | +0.97% |
  | detect-by-path | 57,932 | 0.519 | 0.535 | -2.69% |


The identical-binary control scored stable (preferred-extension +1.70%, detect-by-path +0.18%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-mime.luau)
