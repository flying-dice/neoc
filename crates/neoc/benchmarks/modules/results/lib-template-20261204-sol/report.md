# lib:template

Shipped change.

Target. One-shot loop render of 32 context records Guard. Render the same 32 context records using an explicitly compiled template

Pest parser call-limit checks (11) and string matching (7) were the largest target-specific frames. The same one-off AST is compiled on every call despite already having a fixed Tera slot.

Reuse checked source/AST pairs in the two existing one-off slots, bounded to 4 KiB of cached source per escape mode. Use fresh context, and invalidate a source before a failed AST replacement can leave stale metadata.

Top exclusive CPU weights across 182 recorded samples were `[unresolved]` 30.2%, `<pest::parser_state::CallLimitTracker>::enter` 6.8%, `<pest::parser_state::ParserState<tera::parser::Rule>>::match_string` 4.1%.

## Paired measurements

- First candidate scored keep, +33.98% (7/7), guard +0.23%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | one-shot-loop-render | 2,102 | 48.663 | 34.516 | +33.98% |
  | compiled-loop-render | 3,102 | 30.639 | 31.041 | +0.23% |

- First integrated binary scored keep, +31.85% (7/7), guard +4.16%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | one-shot-loop-render | 2,204 | 47.216 | 31.045 | +31.85% |
  | compiled-loop-render | 3,201 | 38.336 | 31.411 | +4.16% |


The identical-binary control scored stable (one-shot-loop-render +2.14%, compiled-loop-render -0.75%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-template.luau)
