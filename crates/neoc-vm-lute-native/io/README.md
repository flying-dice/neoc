# neoc-vm-lute-io: `@lute/io`

Lute's `@lute/io` module for neoc: `write(...)`, which writes its arguments (strings, or numbers made strings) to
standard output without a newline, and `read()`, which gives what one read of standard input returns and raises
`end of file` at the end of the input. A script loads it with `require("@lute/io")` once it is granted
(`neoc run --allow @lute/io`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with everything the
module can do ([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

As in Lute, the calling thread yields while it reads or writes and the scheduler's other threads run meanwhile. Each
stream has a thread of its own (as each of Lute's has a libuv stream): writes are queued in the order of the calls and
written in that order; a read asks the input's thread for one chunk, and the chunks go to the reads in the order they
were called, each to the oldest read still waiting. A read given up (its coroutine closed, its task cancelled) leaves
nothing behind that keeps the program alive, and what was read for it goes to the next read.

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/io.luau`: the API (`write(...: string)`, `read(): string`).
- `lute/io/src/io.cpp`: the behaviour, which wins where it differs from the definitions: `read` is one read of the
  stream, not a line, and raises `end of file` where the definition promises a string; `write` goes to the descriptor
  at once, past `print`'s buffer, so in Lute a script that mixes the two may see them in any order. The `neoc` command
  sends each printed line out at once too, so there they come in the order of the calls (story 024).

Where neoc differs from Lute, story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`): Lute refuses a standard stream that is not
a terminal, a pipe or a file (`Unsupported stdout type`) and neoc reads and writes whatever it is; and two reads
waiting on the one input at once are neoc's own order (in Lute the second `uv_read_start` replaces the first and the
script waits for ever), the scenario for it tagged `@neoc-only`.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, the argument checks worded as Lute words them, the stream threads and the line of reads |
| `src/lib_tests.rs` | unit tests: who gets which chunk, the writes, the real streams in a child process, and the failures only the system causes, through seams |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status.
Each expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run <file>`). They run in
`neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate.
The unit tests cover the variants the stories leave out and the failures only the system can cause.

```sh
# the unit tests
cargo test -p neoc-vm-lute-io

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/io/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-io both neoc-vm-lute-io
```
