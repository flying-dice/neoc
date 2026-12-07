# 2026-12-07 · Reading a string reader to the end costs less; packaging grew with the binary

`reader:read_all()` on a reader from `io.from_string` now takes between a third and three quarters of the time it did for 56 KiB, depending on the host (a Linux VM and a macOS machine measured). What it returns, and how it fails, are unchanged. `compile.bundle` is unchanged: it costs more than its reference because the binary it copies grew.

## Conditions

- Committed head (`9bf86be9`) against `339b1a2b`, built and compared by the runner on an Apple M5 (macOS, unpinned): 26.4 µs against 36.9 µs, 27.8% saved, 7 of 7 pairs; guard 4.0% slower, within the limit.
- One 4 vCPU cloud VM (Intel Xeon @ 2.30 GHz, Linux, glibc, ext4), each run pinned to one CPU, `profiling` builds of `main` (v0.3.0) and of the change, seven alternating pairs of the module runner's workloads. The change was measured from a working tree, with each binary's SHA-256 recorded.
- This follows the [2026-12-07 calibration](2026-12-07-task-spawn-await-regression.md), which reported both workloads slower than their references.

## Observation

| Workload | v0.3.0 | Now | Time saved |
| --- | ---: | ---: | ---: |
| `io.from_string(56 KiB):read_all()`, Linux VM, working tree | 35.0 µs | 12.7 µs | 64% |
| `io.from_string(56 KiB):read_all()`, macOS, committed head | 36.9 µs | 26.4 µs | 28% |

- A string reader kept its bytes until Luau collected the reader, and Luau does not count that memory, so a script creating many readers grew the heap between collections. `read_all` now moves the bytes out, and they go as soon as the string is made.
- Paired with the commit the references were recorded at, on the same VM, `main`'s read-all cost was within 1.3%: the 12 to 15% growth reported from the hosted runner did not reproduce there. Its cause remains unresolved; the two revisions differ in their `mlua-ir` pins, and nothing measured isolates that.
- Packaging was 13.2% slower than at that commit, the same as reported, because the binary it copies had grown 11%. `compile.bundle` reads the whole running binary into memory and writes it back. A kernel file-to-file copy saved 27 to 40% of that time, but it truncated an existing output before copying, so it was withdrawn; doing it safely means building the executable beside the output and renaming it into place, which is a decision still to make.

## Consequence

- To release a string reader's memory before the collector runs, read it to the end with `read_all`. A reader that is only partly read keeps its bytes until it is collected.
- Packaging time follows the size of the `neoc` that runs `compile.bundle`.
- [Workloads, controls, paired samples and the reference pairing](../../../crates/neoc/benchmarks/modules/results/io-compile-20261207-cloud/report.md)
