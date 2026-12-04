# std:fs

Original source.

List 32 regular files in a private temporary directory; guard verifies a warm 56 KiB binary file read. No persistent contents and no cold-disk claim.

The first identical-binary control was noisy (+5.59% on the read guard). The preserved retry was stable (-0.07% target, +2.35% guard). The target profile was dominated by worker waits and filesystem syscalls, including 36 getdirentries and 23 open leaf samples.

Retain the existing directory read. The required filesystem traversal, sorted entry output, and guarded blocking-I/O handoff dominate the measured path.

Top exclusive CPU weights across 729 recorded samples were `__psynch_cvwait` 77.5%, `__getdirentries64` 5.5%, `__open_nocancel` 3.3%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.30% (4/7), guard +0.63%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | list-32-file-directory | 2,054 | 48.449 | 51.537 | +0.30% |
  | read-56-kib-file | 4,346 | 22.142 | 22.008 | +0.63% |


The identical-binary control scored stable (list-32-file-directory -0.07%, read-56-kib-file +2.35%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were `lib:tempfile`.

Archived 1 earlier scored control attempt(s).

[Control](control.json) · [Final comparison](comparison.json) · [control-attempt1](control-attempt1.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-fs.luau)
