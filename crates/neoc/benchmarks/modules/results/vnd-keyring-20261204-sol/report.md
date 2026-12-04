# vnd:keyring

Original source.

Search 129 mock-store credentials for 64 matches; guard a binary credential read. Setup checks absent and invalid UTF-8 secret behavior. The platform keychain is never opened.

The mock search profile was dominated by blocking-worker waits and signals. Active movement was spread across bridge conversion and the mock dispatch.

Retain the blocking-store boundary. The mock path does not establish the cost of platform credential stores or justify changing their scheduling.

Top exclusive CPU weights across 722 recorded samples were `__psynch_cvwait` 74.5%, `[unresolved]` 5.7%, `__psynch_cvsignal` 3.5%.

## Paired measurements

- First candidate has no scored comparison.
- Unchanged-source recheck scored review, +0.46% (4/7), guard +6.24%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | mock-search-64-of-129 | 5,746 | 21.116 | 23.485 | +0.46% |
  | mock-binary-secret-read | 6,926 | 14.294 | 13.402 | +6.24% |

- First integrated binary scored review, +3.01% (4/7), guard -7.57%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | mock-search-64-of-129 | 4,373 | 23.493 | 24.028 | +3.01% |
  | mock-binary-secret-read | 7,928 | 11.834 | 12.739 | -7.57% |


The identical-binary control scored stable (mock-search-64-of-129 -1.78%, mock-binary-secret-read +1.20%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [Unchanged-source recheck](final-recheck.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-keyring.luau)
