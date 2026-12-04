# lib:ini

Shipped change.

Target. Parse 128 sections and 8,084 input bytes with custom delimiters/comments and key folding Guard. Stringify a two-section config with sorted keys and a bare flag

The profile includes rust-ini parse_str_until (11), module parse (7), Vec reserve (5), and memory moves (4). Normalization currently builds a temporary escaped String for each section/key/value and formats it into the final input.

Write escaped characters directly to the normalized document while preserving delimiter and comment semantics, line positions, and Unicode.

Top exclusive CPU weights across 184 recorded samples were `[unresolved]` 26.5%, `<ini::Parser>::parse_str_until` 6.4%, `<core::hash::sip::Hasher<core::hash::sip::Sip13Rounds> as core::hash::Hasher>::write` 5.4%.

## Paired measurements

- First candidate scored keep, +8.46% (7/7), guard +2.43%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | custom-delimiters-and-comments | 406 | 248.701 | 227.654 | +8.46% |
  | stringify-config | 44,026 | 2.193 | 2.147 | +2.43% |

- First integrated binary scored keep, +9.54% (7/7), guard +1.34%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | custom-delimiters-and-comments | 385 | 239.115 | 215.069 | +9.54% |
  | stringify-config | 48,227 | 2.207 | 2.232 | +1.34% |


The identical-binary control scored stable (custom-delimiters-and-comments +0.55%, stringify-config +0.94%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-ini.luau)
