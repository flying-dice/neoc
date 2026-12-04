# lib:semver

Original source.

Target. Coerce an embedded prerelease from 47 bytes of release text Guard. Check the prerelease against a two-comparator range

The bounded regex backtracker led with 22 leaf samples, and the hybrid search accounted for another 11. The convenience capture method allocates capture storage each call.

Reuse the fixed regex capture slots per thread through captures_read. Pattern, Unicode acceptance, parse priority and handling of overflow and pre-release text stay intact.

Top exclusive CPU weights across 181 recorded samples were `[unresolved]` 25.4%, `<regex_automata::nfa::thompson::backtrack::BoundedBacktracker>::search_imp` 12.7%, `luau_execute<false>(lua_State*)` 5.8%.

## Paired measurements

- First candidate scored review, +0.72% (6/7), guard +1.36%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | coerce-release-text | 123,099 | 0.797 | 0.793 | +0.72% |
  | satisfies-prerelease-range | 220,461 | 0.460 | 0.463 | +1.36% |

- First integrated binary scored review, +1.26% (4/7), guard -3.11%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | coerce-release-text | 87,769 | 1.082 | 1.044 | +1.26% |
  | satisfies-prerelease-range | 205,701 | 0.476 | 0.493 | -3.11% |


The identical-binary control scored stable (coerce-release-text +0.86%, satisfies-prerelease-range -0.02%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-semver.luau)
