# std:path

Original source.

Normalize 64 groups of duplicate separators, dots, and parent traversals in a relative path. Guard checks an extension replacement.

The top sampled native work was standard path component iteration (62 leaves), followed by byte copying (26).

Keep platform-native path parsing. Replacing it with a second parser risks Windows prefix and Unix raw-byte rules for a workload dominated by necessary component parsing.

Top exclusive CPU weights across 195 recorded samples were `<std::path::Components as core::iter::traits::iterator::Iterator>::next` 36.7%, `[unresolved]` 17.1%, `_platform_memmove` 14.6%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -2.33% (0/7), guard +0.85%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | normalize-64-relative-segments | 42,658 | 2.258 | 2.286 | -2.33% |
  | replace-file-extension | 187,115 | 0.539 | 0.540 | +0.85% |


The identical-binary control scored stable (normalize-64-relative-segments +1.62%, replace-file-extension -1.69%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-path.luau)
