# `@neoc/io` read-all and `@neoc/compile` packaging, 2026-12-07

The follow-up to the 2026-12-07 calibration (NEOC-711), which reported two smaller increases besides the `@neoc/task`
regression: `@neoc/io/read-all-56-kib-string` (neoc 12 to 15% slower) and `@neoc/compile/package-standalone-script`
(ratio to OpenResty +27%, with the control 11% faster). [Journal entry](../../../../../../_docs/performance/log/2026-12-07-read-all-and-compile-costs.md)

What ships: the `@neoc/io` change. The `@neoc/compile` candidate was measured and withdrawn (below); packaging is
unchanged.

## Builds and host

- Baseline: `main` at `339b1a2b` (v0.3.0), the `profiling` profile, built by `run.py build`.
- Candidate: the same commit with the change applied as a working tree, built with the same toolchain (Rust 1.100.0), profile and flags. The runner's `compare` refuses an uncommitted candidate, so the pairs were taken with [`paired.py`](paired.py): the runner's own driver, command line, calibration and seven alternating pairs, with each binary's SHA-256 recorded in place of a commit. These are the cloud VM figures in the tables below, taken before review; the section "Committed head, local" is the archived `run.py` comparison of the committed head.
- Host: a 4 vCPU cloud VM (Intel Xeon @ 2.30 GHz, Linux 6.18, glibc 2.39, ext4), every run pinned to one CPU (`taskset -c 2`). Unpinned, the identical-binary control was noisy (±30% per sample); pinned, it was stable.
- No `perf` access (the kernel's `perf_event_paranoid` is 2 and was left alone), so there is no CPU profile. Costs were split with diagnostic timings in Luau and `strace` instead.

## `@neoc/io`: read-all

| Workload | main | This change | Median paired reduction | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| read-all 56 KiB | 35.0 µs | 12.7 µs | 63.6% | 7 of 7 |
| read first CRLF line (guard) | 1.09 µs | 1.06 µs | 2.8% | 6 of 7 |

`io-paired.json`, the working-tree change on the cloud VM (earlier than the committed head). The identical-binary control (`io-control.json`, the runner's report) was
+0.16% and -0.75%, stable; a later one was -0.69% and -1.20%. Earlier versions of the change (making the Lua string in
place rather than moving the bytes out) saved 60.5% to 67.3%.

Where the time went: `read_all` copied what was left into a new 56 KiB `Vec`, then into a Lua string, and the reader's
own 56 KiB stayed allocated until Luau's collector finalized the reader. Luau does not see that memory, so between
collections every new reader grew glibc's arena for the script's thread with an `mprotect` call (about 6,100 calls for
3,000 iterations under `strace`). `read_all` on a string reader now moves the rest out of the reader (no copy) and the
reader holds nothing after, so the bytes go as soon as the string is made and the next reader reuses the memory. With
no memory for the string it raises and leaves the reader read to the end, as every reader always did.

Dropped along the way: handing back the script's own string untouched (the reader held a Lua reference to it, and
readers with live references cost more than the copy saved), and making the string in place (it returned a typed error
where the other readers raise).

### Committed head, local (the archived comparison)

Review asked for the committed change, built and compared by the runner. `run.py build` of the merge base `339b1a2b`
(v0.3.0) and of the PR head `9bf86be9` (both clean commits, `profiling`, Rust 1.100.0), then `run.py compare --module
@neoc/io` with the identical-binary control first, on a different host: an Apple M5 (arm64, macOS 27.0.1), unpinned,
which is not the cloud VM. Archived as [`io-control-local-macos.json`](io-control-local-macos.json) and
[`io-paired-committed-9bf86be9.json`](io-paired-committed-9bf86be9.json); the decision the runner printed is `keep`.

| Workload | 339b1a2b | 9bf86be9 | Median paired reduction | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| read-all 56 KiB | 36.9 µs | 26.4 µs | **27.8%** | 7 of 7 |
| read first CRLF line (guard) | 1.85 µs | 1.83 µs | -4.0% (4.0% slower) | 3 of 7 |

The control read +4.23% and +1.42%, which the runner accepts (limit 5%) but is close to it for the target; the
guard's 4.0% is within the 5% limit and inside the control's own spread, and its pairs split 3 of 7. So the committed
change is a gain of about 28% here, not the 63.6% measured on the cloud VM: the saving depends on the host's
allocator, which is the mechanism described above (glibc growing its arena per reader). The 63.6% is the Linux VM's
figure for a working-tree build and is kept as such; no committed-head run was made on Linux.

Controls not run: the OpenResty ratio pairing (Docker and OpenResty), the Linux pinned control on the committed head,
and `perf` profiling (as above).

## `@neoc/compile`: packaging (candidate withdrawn)

The candidate replaced reading the whole running binary into memory and writing it back with a kernel file-to-file copy
(`copy_file_range`) and an append. Paired against `main` (`compile-withdrawn-candidate-paired.json`, with
`fixtures/lib-compile.luau`, the OpenResty pairing's fixture plus a guard):

| Workload | main | Candidate | Median paired reduction | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| package a standalone script | 260 ms | 192 ms | 26.5% | 7 of 7 |
| reject a missing entrypoint (guard) | 6.07 µs | 6.25 µs | -1.6% | 3 of 7 |

Two earlier pairings saved 40.5% and 32.4%; `main`'s time moved with the VM's disk, the candidate's stayed near 192 to
212 ms. The compile control (`compile-control.json`) was stable for the target (+1.82%) and noisy for the 6 µs guard.

Review found that it truncated an existing output before the copy, so a stub that failed mid-copy left the output
empty, where `main` reads the whole stub first; and on Windows a hard link to the stub could not be told from another
file. Doing it safely means building the executable in a staging file beside the output and renaming it into place,
which changes what replacing an output means (a new file, so a symbolic link or hard link at the output is replaced
rather than written through, the output's directory must be writable, and the old file's permissions are not kept
unless copied). That is a design change, left for a decision (NEOC-711).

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

- The hosted runner's 12 to 15% read-all slowdown did not reproduce on the cloud VM (1.3%). Its cause remains
  unresolved. The two revisions differ in their `mlua-ir` pins (`c5ff8c72` at the reference commit, `f54e0663` at
  `main`), among other changes; nothing here isolates which, if any, accounts for it. The change above is a gain on
  both hosts measured.
- The packaging growth is real and is the binary's: the profiling binary grew from 230.6 MB to 256.7 MB (+11.3%)
  between the two commits, and packaging copies every byte through memory.

## Tests

- `cargo test -p neoc-vm-std` (217 passed); `cargo clippy -p neoc-vm-std --all-targets -- -D warnings` clean.
- A test through the Lua API checks that, with no memory for the string, `read_all` raises and leaves both a string reader and a stream reader read to the end.
- `cargo test -p neoc-vm --test it -- scripts:: strict_luau` (the scripts suite and the strict-Luau check) passed.
- `cargo llvm-cov`: every line the change adds or touches is covered.
- The generated declarations (`types.d.luau`, `types.d.ts`, `schema.json`) are byte-identical before and after.
- `neoc-vm-std` has no `features/` folder. The workspace gate (`scripts/check-neoc.sh`) was not run: it runs every crate's suite.
