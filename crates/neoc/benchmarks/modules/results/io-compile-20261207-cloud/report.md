# `@neoc/io` read-all and `@neoc/compile` packaging, 2026-12-07

The follow-up to the 2026-12-07 calibration (NEOC-711), which reported two smaller increases besides the `@neoc/task`
regression: `@neoc/io/read-all-56-kib-string` (neoc 12 to 15% slower) and `@neoc/compile/package-standalone-script`
(ratio to OpenResty +27%, with the control 11% faster). [Journal entry](../../../../../../_docs/performance/log/2026-12-07-read-all-and-compile-costs.md)

## Builds and host

- Baseline: `main` at `339b1a2b` (v0.3.0), the `profiling` profile, built by `run.py build`.
- Candidate: the same commit with this change applied as a working tree, built with the same toolchain (Rust 1.100.0), profile and flags. The runner's `compare` refuses an uncommitted candidate, so the pairs were taken with [`paired.py`](paired.py): the runner's own driver, command line, calibration and seven alternating pairs, with each binary's SHA-256 recorded in place of a commit.
- Host: a 4 vCPU cloud VM (Intel Xeon @ 2.30 GHz, Linux 6.18, glibc 2.39, ext4), every run pinned to one CPU (`taskset -c 2`). Unpinned, the identical-binary control was noisy (±30% per sample); pinned, it was stable.
- No `perf` access (the kernel's `perf_event_paranoid` is 2 and was left alone), so there is no CPU profile. Costs were split with diagnostic timings in Luau and `strace` instead.

## Controls (identical binary on both sides)

| Workload | Median paired difference | Decision |
| --- | ---: | --- |
| `@neoc/io` read-all 56 KiB | +0.16% | stable |
| `@neoc/io` read first CRLF line (guard) | -0.75% | stable |
| `@neoc/compile` package a standalone script | +1.82% | |
| `@neoc/compile` reject a missing entrypoint (guard) | -9.06% | noisy |

The compile guard is a 6 µs call measured right after the target's gigabytes of file writes; its control is noisy, so
its comparison below is read as "unchanged" only. Its path (the entrypoint cannot be read) fails before the code this
change touches. `io-control.json` and `compile-control.json` are the runner's reports.

## Paired comparison (main against this change)

| Workload | main | This change | Median paired reduction | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| `@neoc/io` read-all 56 KiB | 35.9 µs | 12.6 µs | **65.0%** | 7 of 7 |
| `@neoc/io` read first CRLF line (guard) | 1.09 µs | 1.06 µs | 2.5% | 6 of 7 |
| `@neoc/compile` package a standalone script | 260 ms | 192 ms | **26.5%** | 7 of 7 |
| `@neoc/compile` reject a missing entrypoint (guard) | 6.07 µs | 6.25 µs | -1.6% | 3 of 7 |

`io-paired.json` and `compile-paired.json`, both from the final candidate. The packaging time of `main` moves with the
VM's disk from run to run while the candidate's stays near 192 to 212 ms: two earlier pairings, of the compile change
alone and of a build before the 1 MiB copy buffer for other systems was added (which changes nothing on Linux), saved
40.5% (339 against 212 ms) and 32.4% (287 against 193 ms), each 7 of 7. Earlier io pairings saved 60.5% and 64.0%.

## Where the time went

- **`@neoc/compile`**: `pack` read the whole running binary into memory (256 MB for this profiling build), grew the
  buffer to append the payload, and wrote it all back. Its cost is proportional to the binary's size. It now reads the
  stub's 20-byte trailer, has the kernel copy the stub file to file (`copy_file_range`, one call), and appends the
  payload and trailer. Where the standard library has no kernel copy (macOS, Windows) it copies a mebibyte at a time
  through a buffer; that path is not measured here.
- **`@neoc/io`**: `read_all` copied what was left into a new 56 KiB `Vec`, then into a Lua string. Worse, the reader's
  own 56 KiB stayed allocated until Luau's collector finalized the reader, and Luau does not see that memory: between
  collections every new reader grew glibc's arena for the script's thread with an `mprotect` call (about 6,100 calls
  for 3,000 iterations under `strace`). `read_all` on a string reader now makes the Lua string from the bytes where
  they are and frees them at once, so the next reader reuses the memory.
- A first attempt, `read_all` handing back the script's own string untouched, was slower than `main` (the reader held a
  Lua reference to it, and readers with live references cost more than the copy saved); it was dropped.

## Is the reported growth real?

[`drift-reference-vs-main.json`](drift-reference-vs-main.json) pairs the commit the references were recorded at
(`9d631038`) with `main`, on this host, with drivers that differ only in the module names they require (`std:io` then,
`@neoc/io` now):

| Workload | Reference commit | main | main slower by |
| --- | ---: | ---: | ---: |
| `io` read-all 56 KiB | 35.3 µs | 35.6 µs | 1.3% |
| `io` read first line | 1.07 µs | 1.10 µs | 2.8% |
| `compile` package a standalone script | 233 ms | 283 ms | 13.2% |
| `compile` reject a missing entrypoint | 5.97 µs | 6.43 µs | 2.0% |

- The read-all growth on the hosted runner does not reproduce here: it is runner drift or a property of that host
  (its allocator and memory), not a change in neoc's code. The change above is a gain either way.
- The packaging growth is real and is the binary's: the profiling binary grew from 230.6 MB to 256.7 MB (+11.3%)
  between the two commits, and packaging copied every byte through memory.

## Tests

- `cargo test -p neoc-vm-std` (217 passed), `cargo test -p neoc-vm-lib-compile` (21 passed); `cargo clippy -p <crate> --all-targets -- -D warnings` clean for both.
- `cargo test -p neoc-vm --test it -- scripts:: strict_luau` (the scripts suite and the strict-Luau check) passed.
- `cargo test -p neoc --test package compiled` (the `neoc compile` command, which calls `pack` too) passed.
- `cargo llvm-cov`: every line this change adds or touches in both crates is covered.
- The generated declarations (`types.d.luau`, `types.d.ts`, `schema.json`) are byte-identical before and after.
- Neither crate has a `features/` folder. The workspace gate (`scripts/check-neoc.sh`) was not run: it runs every crate's suite.
