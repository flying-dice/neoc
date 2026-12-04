# lib:tempfile

Original source.

Create and explicitly close a named file under an owned temporary root, checking the suffix. Guard creates and closes a directory. No outputs are kept.

Creation and cleanup are syscall-dominated, with 113 open, 57 unlink and nine close CPU leaf samples.

Retain the temporary-file lifecycle and exclusive random file creation.

Top exclusive CPU weights across 205 recorded samples were `__open` 57.1%, `__unlink` 29.2%, `close` 4.9%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +2.01% (5/7), guard +0.88%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | create-and-close-named-tempfile | 974 | 92.894 | 91.057 | +2.01% |
  | create-and-close-named-tempdir | 612 | 140.310 | 139.889 | +0.88% |


The identical-binary control scored stable (create-and-close-named-tempfile -2.84%, create-and-close-named-tempdir -1.61%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-tempfile.luau)
