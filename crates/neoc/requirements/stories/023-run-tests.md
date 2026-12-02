---
type: story
importance: "Should have"
---

# Run test files and read the verdict

As a product engineer or CI author, I want `neoc run` on a test file to report passed and failed counts and fail the run when a test fails, so that the same command is my test runner and my CI gate.

## Acceptance criteria

- A file named `*.test.lua` or `*.spec.lua` that uses `lib:test` ends with `N passed` (green) or `N passed, M failed` (red), and the process exits 1 when any test failed.
- Several test files print one line each (`✓ path (N passed)` or `✗ path (N passed, M failed)`) and a total.
- A test that does not end within 60 seconds (`NEOC_TEST_TIMEOUT_SECS` changes the limit) is reported by name as `timed out after <n>s` and the process exits 124.
- A file with any other name is run but not summarised, and a failing test in it does not fail the run.
- The test file needs `lib:test` allowed, like any module; the `luau-lib` template allows it in its `neoc.json`.
- The summary uses colour codes whether or not the output is a terminal.

**Status today:** met 1, 2, 3, 4, 5, 6; criterion 4 is what the code does and is questioned in open question 20 (`*.test.luau` is not summarised).

*Inferred from the code, its tests and the feature file; the README does not describe test running.*

## Related

- Story: [Run many scripts and globs in one command](022-run-many-scripts-and-globs.md)
- Story: [Rely on the exit status and a clean shutdown](024-rely-on-exit-status.md)
