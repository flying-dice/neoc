# vnd:agent_client_protocol

Original source.

Send one 16-line prompt over a persistent session to a deterministic Python 3 JSON-RPC agent and verify 16 answer chunks and end_turn. Guard checks one Unicode update. Extra grant std:process. The local peer exercises the callback transport and excludes model inference.

The target profile was dominated by waiting for the child protocol stream and events. Sampled active work included copies and deserialization without a dominant ACP-specific function.

Retain the ACP session and callback transport. The available profile does not support changing the ordering or buffering of updates.

Top exclusive CPU weights across 596 recorded samples were `__psynch_cvwait` 35.3%, `kevent` 25.8%, `[unresolved]` 18.0%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary before the fixes scored review, -5.70% (2/7), guard -1.21%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | prompt-with-16-updates | 198 | 611.930 | 646.824 | -5.70% |
  | prompt-with-one-unicode-update | 1,082 | 72.343 | 74.025 | -1.21% |

- Unchanged-source recheck scored review, -1.30% (2/7), guard -2.72%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | prompt-with-16-updates | 213 | 490.761 | 466.002 | -1.30% |
  | prompt-with-one-unicode-update | 1,261 | 78.966 | 81.561 | -2.72% |

- Verified binary scored review, +9.98% (5/7), guard -14.65%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d4b9728fce72` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | prompt-with-16-updates | 170 | 913.762 | 927.590 | +9.98% |
  | prompt-with-one-unicode-update | 809 | 123.746 | 145.384 | -14.65% |


The identical-binary control scored stable (prompt-with-16-updates +0.68%, prompt-with-one-unicode-update +0.16%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:process`.

Archived 1 earlier scored control attempt(s).

[Control](control.json) · [Final comparison](comparison.json) · [Comparison before the fixes](final-before-fix.json) · [Unchanged-source recheck](final-recheck.json) · [Control before the fixture fix](control-before-fix.json) · [final-cleanup-recheck](final-cleanup-recheck.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-agent_client_protocol.luau)
