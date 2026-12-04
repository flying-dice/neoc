# lib:compile

Original source.

Pack a small real entrypoint using the current executable, then receive output_unwritable when the destination is a directory. This exercises reading and packing but avoids rewriting a roughly 120 MB binary each iteration. Guard checks an early missing entry point.

Reading the running executable dominated the target CPU leaves (140 read samples).

Retain the existing packing path. Short-circuiting the deliberate output error could change which source/stub/output failure wins and would measure only that error case.

Top exclusive CPU weights across 212 recorded samples were `read` 52.3%, `__open` 4.1%, `[unresolved]` 4.0%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -0.67% (2/7), guard -2.57%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | pack-running-binary-to-unwritable-directory | 8 | 13100.469 | 13012.338 | -0.67% |
  | reject-missing-entrypoint | 26,772 | 4.439 | 4.735 | -2.57% |


The identical-binary control scored stable (pack-running-binary-to-unwritable-directory -1.56%, reject-missing-entrypoint +2.42%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:fs`, `lib:tempfile`.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-compile.luau)
