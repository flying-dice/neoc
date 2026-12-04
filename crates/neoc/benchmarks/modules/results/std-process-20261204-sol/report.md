# std:process

Original source.

Run the platform shell to emit one fixed string, drain captured stdout to EOF, check exit zero, and close. Guard rejects an empty executable name before spawning.

The native profile was dominated by waits, with 1016 condition-variable waits and 253 kevent samples across threads; process creation itself had 20 posix_spawn leaves.

Retain the process implementation. The workload actually starts, drains and reaps a shell; removing the awaited lifecycle or pipe boundaries would change behavior.

Top exclusive CPU weights across 1236 recorded samples were `__psynch_cvwait` 82.8%, `kevent` 13.1%, `__posix_spawn` 3.3%.

## Paired measurements

- First candidate has no scored comparison.
- Unchanged-source recheck scored review, +1.30% (4/7), guard -0.21%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | spawn-read-pipe-and-wait | 45 | 2593.436 | 2567.334 | +1.30% |
  | reject-empty-program | 26,045 | 3.607 | 3.601 | -0.21% |

- First integrated binary scored review, -6.26% (1/7), guard -1.67%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | spawn-read-pipe-and-wait | 34 | 2557.286 | 2707.898 | -6.26% |
  | reject-empty-program | 28,077 | 3.399 | 3.417 | -1.67% |


The identical-binary control scored stable (spawn-read-pipe-and-wait -0.01%, reject-empty-program -0.12%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `std:env`.

[Control](control.json) · [Final comparison](comparison.json) · [Unchanged-source recheck](final-recheck.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-process.luau)
