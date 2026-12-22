---
type: story
importance: "Should have"
---

# Rely on the exit status and a clean shutdown

As a CI author or someone wrapping neoc in a script, I want a run's exit status and its cleanup to be predictable, so that a pipeline can branch on the result and nothing is left running.

## Acceptance criteria

- A run that succeeds exits 0.
- Every failure of a run exits 1: a script error, a refused module, an invalid `neoc.json`, an unknown module name, an unreadable package, a failed test, a failed background task started with `@neoc/task` that nothing awaits or a failed thread of `@lute/task` (each said on stderr once, when it fails, as Lute says it, and the run goes on).
- A run lasts until no work is left, as Lute's does: the threads the script started (`@neoc/task` tasks, `@lute/task` threads) and what they wait for (timers, file and process calls) run to their end after the main script returns, and a live handle (an open `@lute/fs` watcher) keeps the run going until it is closed. A script error ends the run at once, with status 1.
- A mistake in the command line (an unknown subcommand, an unknown flag before the script, a removed flag; a path after `-e <source>` is the snippet's argument, [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)) exits 2.
- A test that hangs past its limit exits 124.
- A process the script started with `@neoc/process` or `@lute/process` does not outlive the run, however the run ends (success, error, failed test, timeout).
- Ctrl-C and SIGTERM end a run, as Lute's ends on Ctrl-C, whatever the script is doing (a loop that never yields included). The first signal fires the shutdown signal (`@neoc/workers`' `on_shutdown`): a script waiting on it is left to clean up, and the run ends when the script and its background work have; any other run ends there, with status 130 (SIGINT) or 143 (SIGTERM). A second signal ends the run at once, with the status of that signal.
- An operator can opt into a standalone script execution trace for file, inline, package and compiled runs. The capture records runtime phase names, durations and exit code. Detailed Rust–Luau binding names require a separate switch. Source, paths, arguments, logs, errors and payloads stay out of the capture. Script output and exit status retain their usual meaning. One capture command saves the trace archive, timeline and report, including for short successful scripts.
- A line `print` writes has left neoc when `print` returns, whether standard output is a terminal, a pipe or a file. Whoever reads the other end sees it while the script still runs or waits, it is kept however the process then ends (SIGKILL included), and it comes before anything the script writes to standard output afterwards (`@lute/io`'s `write`, a child process that shares the output). Lute holds the output back until it exits or a block fills ([story 030](030-run-my-lute-project-unchanged.md), known differences); the bytes `print` writes are the same.

**Status today:** met 1 to 9 (9 by [the feature](../../features/024-rely-on-exit-status.feature); 8 verified against local Jaeger across all four execution modes; 2, 3 and 7 by [the feature](../../features/024-rely-on-exit-status.feature): tasks are drained since story 030 step 8, and 7 follows the rule that settled open question 21; the spec checks 7 too, with the status 130 that rule gives, since its strict xfail from before the rule was removed).

*Inferred from the code and its tests.*

## Related

- Story: [Run test files and read the verdict](023-run-tests.md)
- Story: [Understand a failure from its message](017-understand-a-failure.md)
