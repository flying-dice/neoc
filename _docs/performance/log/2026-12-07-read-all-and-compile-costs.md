# 2026-12-07 · Reading a string reader to the end, and packaging an executable, cost less

`reader:read_all()` on a reader from `io.from_string` now takes about a third of the time it did for 56 KiB, and `compile.bundle` takes a quarter to two fifths less time to write an executable on Linux. What either returns or writes is unchanged.

## Conditions

- One 4 vCPU cloud VM (Intel Xeon @ 2.30 GHz, Linux, glibc, ext4), each run pinned to one CPU, `profiling` builds of `main` (v0.3.0) and of the change, seven alternating pairs of the module runner's workloads. The change was measured from a working tree, with each binary's SHA-256 recorded.
- `compile.bundle` packaged a one-line script into a copy of a 256 MB binary (the profiling build; a release build is smaller and so cheaper still).
- This follows the [2026-12-07 calibration](2026-12-07-task-spawn-await-regression.md), which reported both workloads slower than their references.

## Observation

| Workload | v0.3.0 | Now | Time saved |
| --- | ---: | ---: | ---: |
| `io.from_string(56 KiB):read_all()` | 35.9 µs | 12.6 µs | 65% |
| `compile.bundle` of a one-line script | 260 ms | 192 ms | 27% to 40% |

- A string reader kept its bytes until Luau collected the reader, and Luau does not count that memory, so a script creating many readers grew the heap between collections. `read_all` now frees them as soon as it has read them.
- `compile.bundle` read the whole running binary into memory and wrote it back. On Linux the kernel now copies it from file to file (`copy_file_range`); elsewhere it is copied a mebibyte at a time, which was not measured. The saving varied between three runs (27%, 32%, 40%) with the VM's disk; the new time did not.
- Paired with the commit the references were recorded at, on the same VM, `main`'s read-all cost was within 1.3%: the 12 to 15% growth reported from the hosted runner did not reproduce. Packaging was 13.2% slower, the same as reported, because the binary it copies had grown 11%.

## Consequence

- To release a string reader's memory before the collector runs, read it to the end with `read_all`. A reader that is only partly read keeps its bytes until it is collected.
- Packaging time follows the size of the `neoc` that runs `compile.bundle`. On Linux file systems that share copied blocks (Btrfs, XFS with reflink) the kernel can share them instead of copying; that was not measured.
- [Workloads, controls, paired samples and the reference pairing](../../../crates/neoc/benchmarks/modules/results/io-compile-20261207-cloud/report.md)
