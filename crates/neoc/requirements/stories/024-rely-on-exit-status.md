---
type: story
importance: "Should have"
---

# Rely on the exit status and a clean shutdown

As a CI author or someone wrapping neoc in a script, I want a run's exit status and its cleanup to be predictable, so that a pipeline can branch on the result and nothing is left running.

## Acceptance criteria

- A run that succeeds exits 0.
- Every failure of a run exits 1: a script error, a refused module, an invalid `neoc.json`, an unknown module name, an unreadable package, a failed test, a failed background task started with `std:task`.
- A mistake in the command line (an unknown subcommand or flag, `-e` with paths, a removed flag) exits 2.
- A test that hangs past its limit exits 124.
- A process the script started with `std:process` does not outlive the run, however the run ends (success, error, failed test, timeout).
- Ctrl-C and SIGTERM do not kill the run outright: they tell the script to shut down (what `std:workers` offers as `on_shutdown`), and the run ends when the script and its background work have.

**Status today:** met 1, 2, 3, 4, 5; partly met 6 (a script that never waits for the shutdown signal may not be interruptible: open question 21).

*Inferred from the code and its tests.*

## Related

- Story: [Run test files and read the verdict](023-run-tests.md)
- Story: [Understand a failure from its message](017-understand-a-failure.md)
