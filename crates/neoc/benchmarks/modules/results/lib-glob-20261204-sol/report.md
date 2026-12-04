# lib:glob

Shipped change.

Match a 49-byte visible path against 24 precompiled rules and verify all 12 matching positions. Guard checks two dotted rules on a 48-byte backslash path. Setup checks malformed and overlength patterns and a full miss.

The visible target profile had 16 leaf samples in memchr and 10 in the per-result dotfile filter. The filter repeatedly split the same path even though its hidden-component status is constant.

Borrow slash-only paths, check hidden status once for GlobSet:matches, and filter and convert the already ordered indices in one pass. Backslash normalization and hidden-pattern eligibility stay intact.

Top exclusive CPU weights across 200 recorded samples were `[unresolved]` 16.0%, `core::slice::memchr::memchr_aligned` 7.7%, `luau_execute<false>(lua_State*)` 7.0%.

## Paired measurements

- First candidate scored keep, +16.08% (7/7), guard +19.00%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | visible-overlaps | 45,710 | 2.205 | 1.850 | +16.08% |
  | hidden-backslashes | 50,759 | 1.661 | 1.385 | +19.00% |

- First integrated binary scored keep, +14.60% (7/7), guard +19.06%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | visible-overlaps | 36,283 | 2.580 | 2.195 | +14.60% |
  | hidden-backslashes | 58,623 | 1.600 | 1.338 | +19.06% |


The identical-binary control scored stable (visible-overlaps +0.02%, hidden-backslashes +0.59%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-glob.luau)
