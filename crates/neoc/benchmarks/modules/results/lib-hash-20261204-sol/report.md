# lib:hash

Original source.

Target. SHA-256 over abc (3 bytes) Guard. BLAKE3 over abc through two streaming updates

The short SHA-256 sample showed 6 leaf memmove hits alongside 5 SHA-256 compression samples. The one-shot wrapper builds the same large state enum as the streaming binding and clones its active variant before finalization.

Call native one-shot digest functions directly, preserving the existing algorithm mapping, xxHash seed and big-endian output. Streaming continues to use the running-state enum.

Top exclusive CPU weights across 188 recorded samples were `[unresolved]` 23.7%, `mach_absolute_time` 21.8%, `_platform_memmove` 3.7%.

## Paired measurements

- First candidate scored review, +0.37% (4/7), guard +0.37%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | sha256-short-one-shot | 176,256 | 0.539 | 0.551 | +0.37% |
  | blake3-streaming | 54,037 | 1.760 | 1.750 | +0.37% |

- First integrated binary scored review, -0.56% (3/7), guard +0.13%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | sha256-short-one-shot | 198,104 | 0.574 | 0.628 | -0.56% |
  | blake3-streaming | 45,507 | 2.166 | 2.175 | +0.13% |


The identical-binary control scored stable (sha256-short-one-shot +0.60%, blake3-streaming -0.55%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-hash.luau)
