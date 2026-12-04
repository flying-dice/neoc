# lib:test

Shipped change.

Search 512 log lines and a final status record for an exact byte substring. Guard locates a table entry by identity. Setup checks binary data and a raised miss.

The profile shows 95 memcmp leaves and 52 Matcher::toContain leaves from comparing a candidate byte window at each offset.

Use the pre-resolved memchr byte-substring search. Empty patterns, non-UTF-8 data, failure raising and table matching retain their behavior.

Top exclusive CPU weights across 196 recorded samples were `_platform_memcmp` 50.0%, `<neoc_vm_lib_test::test::Matcher>::toContain` 28.2%, `[unresolved]` 21.0%.

## Paired measurements

- First candidate scored keep, +96.54% (7/7), guard -0.35%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | find-status-at-end-of-text | 4,068 | 22.831 | 0.770 | +96.54% |
  | match-table-value-by-identity | 62,259 | 1.609 | 1.609 | -0.35% |

- First integrated binary scored keep, +96.81% (7/7), guard -0.10%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | find-status-at-end-of-text | 3,731 | 23.371 | 0.803 | +96.81% |
  | match-table-value-by-identity | 62,643 | 1.748 | 1.760 | -0.10% |


The identical-binary control scored stable (find-status-at-end-of-text -2.69%, match-table-value-by-identity +1.23%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-test.luau)
