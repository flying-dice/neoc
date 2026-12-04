# vnd:portable_pty

Original source.

Spawn a Unix shell on a private terminal, drain a 1 KiB line and verify successful reap. Guard spawns a shell that exits 7 and verifies the exit code. No shared terminal or lingering child process.

One target operation took 9.54 ms and one guard operation 7.67 ms in discovery verification. Initial identical-binary control for process startup exceeded the noise threshold.

Retain terminal lifecycle. Scoring requires a stable control. Both workloads need process creation and reaping and the target also needs live PTY reads.

Top exclusive CPU weights across 487 recorded samples were `__psynch_cvwait` 55.0%, `[unresolved]` 19.7%, `lstat` 7.2%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, -4.48% (2/7), guard +1.36%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | spawn-read-1-kib-and-wait | 32 | 4194.634 | 4299.514 | -4.48% |
  | spawn-and-get-exit-code | 32 | 4141.065 | 4100.857 | +1.36% |


The identical-binary control scored stable (spawn-read-1-kib-and-wait -2.04%, spawn-and-get-exit-code -2.39%). It used a 250 ms calibration target and a cap of 32 iterations per sample. Additional grants were none.

Archived 1 earlier scored control attempt(s).

[Control](control.json) · [Final comparison](comparison.json) · [control-attempt1](control-attempt1.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/vnd-portable_pty.luau)
