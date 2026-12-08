# neoc-vm-lute-process: `@lute/process`

Lute's `@lute/process` module for neoc: run programs and shell command lines, read and change the environment, and
find the home folder, the working folder, the running program and the script's arguments. A script loads it with
`require("@lute/process")` once it is granted (`neoc run --allow @lute/process`, `NEOC_ALLOW`, `neoc.json` or `-A`).
The grant trusts the script to run any program and to read and write the environment
([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/process.luau`: the API and its types (`run`, `system`, `homedir`, `cwd`, `exit`, `execPath`, `env`,
  `args`). v1.0.0 has no `pid` and no `onSignal`, so neither is here.
- `lute/process/src/process.cpp`: the behaviour, which wins where it differs from the definitions (error messages,
  `exit`'s reading of its code, the shell `system` picks, `\r\n` made `\n`).

Where neoc differs from Lute on purpose, the source says so beside the code and story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`): a process the script started ends with the
script (`exit`, Ctrl-C, a closed coroutine), and `env` changes are kept by the module, not written to the program's
own environment (Rust's `setenv` is `unsafe`), so `@neoc/env` and `@neoc/process` do not see them.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, `homedir`, `cwd`, `exit`, `execPath`, `args` |
| `src/spawn.rs` | `run` and `system` |
| `src/env.rs` | `env` |
| `src/uv.rs` | arguments read as Luau's auxiliary library reads them, errors worded as libuv words them |
| `src/*_tests.rs` | unit tests, one file beside each source file |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed, its errors and its
exit status. They run in `neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder
of every runtime crate. The unit tests cover the variants the stories leave out, and the failures only the system can
cause, through seams that stand in for it (a pipe that fails, a `waitid` that is refused, an account with no home).

```sh
# the unit tests
cargo test -p neoc-vm-lute-process --lib

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/process/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box: what only a unit test can cause; `except linux`: counted on Linux, where a
# container reaches it); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-process both neoc-vm-lute-process
```

Most scenarios run programs through `sh` (with `SHELL=/bin/sh` set, whatever the user's shell) and are tagged `@unix`;
`@macos` and `@linux` mark the ones whose answer is the platform's own. `@linux @needs-docker` scenarios run neoc and
Lute side by side in Lute's image, in conditions only a container sets up from outside: a user with no account and no
`HOME`, a seccomp filter that refuses `waitid`, `wait4` or reading a link.
