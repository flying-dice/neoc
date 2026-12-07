---
type: story
importance: "Should have"
---

# Run test files and read the verdict

As a product engineer or CI author, I want `neoc run` on a test file to report passed and failed counts and fail the run when a test fails, so that the same command is my test runner and my CI gate.

## Acceptance criteria

- A file named `*.test.lua` or `*.spec.lua` that uses `@neoc/test` ends with `N passed` (green) or `N passed, M failed` (red), and the process exits 1 when any test failed.
- A test that does not end within 60 seconds (`NEOC_TEST_TIMEOUT_SECS` changes the limit) is reported by name as `timed out after <n>s` and the process exits 124.
- A file with any other name is run but not summarised, and a failing test in it does not fail the run.
- The test file needs `@neoc/test` allowed, like any module; the `luau-lib` template allows it in its `neoc.json`.
- The summary uses colour codes whether or not the output is a terminal.

**Status today:** met all five; the criterion on several test files (one line each and a total) is retired with several scripts in one `run` ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)): `run` takes one test file. The criterion on other names is what the code does and is questioned in open question 20 (`*.test.luau` is not summarised).

*Inferred from the code, its tests and the feature file; the README does not describe test running.*

## Related

- Story: [Run a script by naming it](022-run-many-scripts-and-globs.md)
- Story: [Rely on the exit status and a clean shutdown](024-rely-on-exit-status.md)
