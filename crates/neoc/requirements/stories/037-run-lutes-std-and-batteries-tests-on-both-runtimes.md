---
type: story
importance: "Must have"
---

# Run Lute's standard-library and batteries tests on both runtimes

As a Lute user, I want the complete Lute standard-library and batteries test
suites run on both Lute and neoc, so that I can see exactly which compatibility
cases pass on each runtime.

## Goal

At pinned Lute v1.0.0, execute every `*.test.luau` file recursively under
`tests/std` and `tests/batteries`, and every test case in those files, on both
Lute v1.0.0 and neoc. Both runs use the same test files from the same Lute
checkout. This is separate from story 030's broader `tests/std`, `tests/lute`
and `tests/batteries` scoreboard, which keeps measuring all of it, `tests/lute`
and the native `@lute/*` files included. The same gate compares the public
`@lute/*` entry points of both runtimes, so a gap such as `system.cpus` is
either closed or recorded as a named variance.

## Acceptance criteria

1. The test set is discovered recursively from the pinned Lute checkout; adding
   a test file under `tests/std` or `tests/batteries` includes it in both runs
   without editing a file list. Discovery cannot shrink silently: the 22 files
   of the pinned tree are recorded with their case counts (993 in all) in
   `scripts/lute-paired.baseline.txt`. A recorded file or a whole subtree missing
   from the tree fails the gate, and so does a recorded file that holds more or
   fewer cases than pinned (a case removed or disabled in it), though both
   runtimes would agree on what is left. Files not in the baseline are still
   discovered and judged, without a pinned count.
2. Both runtimes run every discovered file. The report names each file, gives
   the total files and test cases run per runtime, and names every failed case.
3. Every case passes on Lute v1.0.0.
4. Every case passes on neoc except the three named in the Exceptions section.
   Those cases are reported as expected exceptions, never silently skipped or
   counted as passing.
5. A required automated check fails if either runtime omits a file, cannot
   complete a file, reports an unexpected failed case, or runs a different file
   set from the other runtime. It also fails on a scoreboard report that lists a
   file twice or whose total is not its row count, a scoreboard or `lute test`
   run that exits non-zero or ends by a signal (a signal can come with exit code
   0), and a failed case in Lute's own aggregate run even when its total matches.
6. One documented command or CI gate runs both suites on both runtimes; the
   individual runs can also be invoked for diagnosis. The command is
   `scripts/lute.sh run scripts/lute-paired.luau`; it runs in the Linux lane of
   CI's `test` check, which is required. The scoreboard (`scripts/lute-tests.luau`)
   and `lute test <file>` remain the individual runs.
7. The report gives each runtime's case counts as the test reporters print them
   (`Total`, `Passed`, `Failed` on neoc; `Results: P passed, F failed of T` on
   Lute), not a count the gate derives. A file whose counts are missing or do not
   add up (a skipped or lost case), that ran no case, or whose case total differs
   between the runtimes fails the gate. Lute's own discovery
   (`lute test tests/std tests/batteries`) must give the same case total as the
   per-file runs, so a file the gate's walk cannot see is a failure.
8. Every public member of every `@lute/*` module (name and type, to three levels
   deep, `process.env` apart) is on both runtimes, or is named in
   `scripts/lute-surface.variances.json` with its reason. A member only neoc has,
   a member of another type, and a listed variance neoc has closed all fail the
   gate. Today the variances are `luau.typeofModule` (decision 032) and
   `system.cpus`.
9. On a Windows host the repository's coverage tool finds a crate as the workspace
   member of that name in `cargo metadata` and compares its absolute manifest path
   with the checkout's as paths (a drive, backslashes, a space in the checkout's
   name and a UNC prefix are fine; `F:/repo2` is not below `F:/repo`; a registry
   dependency is no member), enumerates sources through the file system rather
   than `find` (System32's `find.exe` can shadow Git's) and fails when it finds
   none, and keeps the unit (white-box) and built-binary (black-box) line reports
   of a crate apart (`white.lcov`, `black.lcov`). Backslash and drive rules apply on
   Windows only: on Unix they are ordinary characters of a file name. A failing
   diagnostic is written even where no `sh` is on PATH. A UNC or extended-length (`//?/F:/...`)
   path given as `--neoc` or `--root` keeps its spelling through the paired gate
   and the scoreboard, because Lute's path module reads both as relative. A public
   module that cannot be loaded on either runtime fails the gate even if both
   report it unavailable.
10. The launchers check completion on every platform: `scripts/lute.sh` and
   `scripts/lute.ps1` run a gate script with a nonce and fail unless its output
   ends with the matching completion record, whatever the exit status
   (`scripts/lute.check.sh`, `scripts/lute.check.ps1`).

## Exceptions

- On neoc only, `std/luau.test.luau` may fail:
  - `LuauTypeofModuleSuite.typeofModuleReturnsTable`
  - `LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithMultipleValues`
  - `LuauTypeofModuleSuite.typeofModuleReturnsTypepackWithVariadicTail`

  Decision 032 records that these cases require Luau's type checker, which
  neoc does not implement. This exception does not apply when the suite runs on
  Lute, and no other cases are excepted. An excepted case that starts to pass
  fails the gate until `scripts/lute-tests.gaps.json` drops it. The gate holds
  that list to exactly these three cases, so a fourth entry cannot accept a
  regression; a `--root` that brings its own `gaps.json` is judged by that file.

## Variances in the public `@lute/*` surface

Measured on 8 December 2026 on Windows x64, with Lute v1.0.0 and the neoc built
from this checkout, over 12 modules (`crypto`, `fs`, `io`, `luau`, `net`,
`net/client`, `net/server`, `process`, `system`, `task`, `time`, `vm`):

- `system.cpus` is a function on Lute and absent on neoc. On Lute it returns one
  `{ model: string, speed: number, times: { user, nice, sys, idle, irq } }` entry
  per logical processor (as many as `threadCount()`, 24 on the test host, `nice`
  always 0 there), all numbers. neoc leaves it out rather than imitate it: the
  per-processor times need platform calls (a Mach call on macOS) that no safe
  Rust API offers, and the workspace forbids unsafe code. The regression
  scenario is `cpus is not in the table` in the system crate's
  `list-the-processors.feature`; the gate lists the variance.
- `luau.typeofModule` is a function on Lute and absent on neoc (decision 032),
  the cause of the three excepted cases above.

Nothing else differs: the other 81 listed members have the same names and types
on both runtimes. `system.tmpdir`, `os`, `arch`, `hostName`, `threadCount` and
the memory and uptime values matched in the same probe.

**Status today:** Met by the command on a clean Linux instance; the CI step has not run yet. `scripts/lute.sh run
scripts/lute-paired.luau` discovers the 22 files (16 std, 6 batteries), runs each
on Lute v1.0.0 and neoc, and checks everything above. Its parsing and verdict are
covered by `scripts/lute-paired.test.luau` (17 cases, one per way it fails
closed), and the scoreboard's new case counts and `--dirs` option by
`scripts/lute-tests.check.luau`. On a clean Linux x86_64 instance (Ubuntu under WSL, a copy of this tree,
its own target directory) it passes: 22 files, 993 cases, Lute 993 pass, neoc 990
pass and the three excepted cases failing. On this Windows x64 host the gate
fails closed on exactly one case, on both runtimes:
`FsSuite.linkAndSymlinkAndCopy`, because the host refuses to create symlinks.
That is a host permission, not a runtime difference, so the exception list is
unchanged; give the test host symlink permission and retest. Measured here: 22
files, 993 cases; Lute 992 pass (aggregate `lute test` agrees: 992 of 993); neoc
989 pass, the three excepted cases and the symlink case failing. The Windows
coverage run for `neoc-vm-lute-system` (the package that stopped at package
discovery) now measures: white box 69 of 69 lines, black box reported apart from
it (Linux- and macOS-tagged scenarios do not run on Windows, so its black-box
line coverage is a report there, not a gate).

## Related

- [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md)
- [Lute is neoc's reference for compatibility and performance](../decisions/026-lute-is-neocs-reference.md)
- [No Luau type checker for now](../decisions/032-no-luau-type-checker-for-now.md)
