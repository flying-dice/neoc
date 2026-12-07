---
type: decision
decided_on: 2026-12-07
---

# Every argument after the script is the script's, and NeoCloud keeps full frames

Decided by the coordinator of the Lute work and approved by the overnight supervisor, 7 December 2026, while settling step 13 of [story 030](../stories/030-run-my-lute-project-unchanged.md) (running a script as `lute run` does). Two questions the step left open are settled together.

## 1. Lute's argument rule, whole

`neoc run` reads its command line as Lute's `handleRunCommand` does:

- neoc's own flags (`--allow`, `-A`/`--allow-all`, `--no-prompt`, `-h`/`--help`) come **before** the script;
- the first argument that is not one of them is the script (a file, a folder or an archive), and `run` takes one;
- **every** argument after it is the script's, as it was written: `--allow`, `-A`, `--no-prompt`, `-h`, `--help`, `-e`, `--eval`, further `.luau` paths and `--` included. `neoc run main.luau --allow x` gives the script `--allow` and `x`; it grants nothing.
- `-e <source>` (`--eval`) stands where the script would: every argument after the source is the snippet's (`neoc run -e 'print(...)' a b`), a path included.
- `neoc main.luau a b` is `neoc run main.luau a b`.

This replaces the partial rule step 13 first shipped (the first unknown flag after the script began its arguments; neoc's flags and further script paths kept their meaning there; a `--` right after the script was neoc's separator). It supersedes these earlier promises:

- [Story 003](../stories/003-grant-modules-with-flags.md): "the order of flags does not matter" now holds among neoc's flags, before the script.
- [Story 020](../stories/020-run-an-inline-snippet.md): `-e` together with a script path is no longer a usage error; what follows the source is the snippet's arguments.
- [Story 021](../stories/021-pass-arguments-to-a-script.md): arguments no longer need a `--`, and a `--` after the script is an argument.
- [Story 022](../stories/022-run-many-scripts-and-globs.md): several scripts and globs in one `run` are retired (its criteria 1 to 7); running a script by naming it stays.
- [Story 023](../stories/023-run-tests.md): the summary of several test files (its criterion 2) is retired; one test file still ends with its verdict.

### Rationale

A Lute user's scripts are command-line tools: `lute run tool.luau --help` and `lute run build.luau -- extra` must reach the script unchanged, or a project does not run on neoc unchanged (story 030's criterion of the same output and exit status). Keeping neoc's flags after the script, or a `--` separator, made the most common tool invocations behave differently from Lute, and any partial rule needs a list of exceptions that users must learn. One script per `run` is what Lute does; a shell loop runs several, and a test suite has its own runner (`@std/test`). Before the first release neoc has no compatibility obligation to keep the old forms ([decision 022](022-no-compatibility-obligations-before-the-first-release.md)), and the change lands in one pull request with every caller in the repository moved to the new form.

## 2. NeoCloud keeps full frames

`neoc run` compiles a script with Lute's settings (optimisation level 2, debug level 2, `lute/require/src/options.cpp`), so a local function called once is inlined and a stack trace lists the frames Lute's does. NeoCloud apps (`crates/neocloud/crates/sandbox`) keep the settings they had before step 13 (optimisation level 1, debug level 1, mlua's defaults): an app's error log keeps the frame of every local function on the way to the failing line (`main.luau:2: in function 'check'`, then the functions that called it), and NeoCloud's performance baseline does not move.

### Rationale

Lute parity is a promise to Lute scripts run by `neoc run`, not to NeoCloud apps, which are never run by Lute. An operator reading an app's error log needs every frame to find the cause, and an engine-wide change would have moved NeoCloud's measured baseline without a NeoCloud reason.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Story: [Pass arguments to a script](../stories/021-pass-arguments-to-a-script.md)
- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Run an inline snippet](../stories/020-run-an-inline-snippet.md)
- Story: [Run many scripts and globs in one command](../stories/022-run-many-scripts-and-globs.md)
- Story: [Run test files and read the verdict](../stories/023-run-tests.md)
- Decision: [Be a drop-in replacement for Lute](025-be-a-drop-in-replacement-for-lute.md)
- Decision: [Lute is neoc's reference](026-lute-is-neocs-reference.md)
