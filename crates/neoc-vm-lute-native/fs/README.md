# neoc-vm-lute-fs: `@lute/fs`

Lute's `@lute/fs` module for neoc: a read-only table of fifteen functions over files and folders. `open`, `read`,
`write` and `close` work through a file handle; `remove`, `mkdir`, `rmdir`, `copy`, `link`, `symlink` and `listdir`
change and list the file system; `stat`, `type` and `exists` ask what a path leads to; `watch` calls a function back
when something in a folder, or the file itself, changes. A script loads it with `require("@lute/fs")` once it is
granted (`neoc run --allow @lute/fs`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with everything
the module can do ([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

As in Lute, every function but `watch` yields while the system works: the work runs on a thread of its own and the
script's other tasks run meanwhile, so a task that opens a named pipe to read does not stop the one that writes it.
Arguments are checked before the call yields, so their errors name the calling line; what the system refuses is raised
as a plain string, `Error opening file <path>: <libuv's text>`, the message alone.

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/fs.luau`: the API.
- `lute/fs/src/fs.cpp` and `lute/fs/src/fs_impl.cpp`: the behaviour, which wins where it differs from the definitions.
  A file handle is a light userdata (`typeof` says `userdata`), `open` derives libuv's flags from the mode string one
  character at a time (`"x"` makes a read-only handle on a new file, `"a"` does not create the file), `copy` is
  `uv_fs_copyfile` with no flags (a file copied onto itself succeeds), `listdir` is `scandir` sorted by `alphasort`
  and says `link` for a link, and `stat`, `type` and `exists` follow links. The pinned Lute has no `readIntoBuffer`.
- libuv 1.50's wording of the system's errors (`uv_strerror`): on Unix by the error number, on Windows after
  `uv_translate_sys_error` (`src/windows.rs`, a table over numbers that is built and tested on every system).

Where neoc differs from Lute, story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`):

- `watch` on macOS calls back once per event notify reports, where Lute calls back once per FSEvents record, so a
  script sees the same names more often ([guide](../../../_docs/fs/neoc.md)). It does not miss a change made right
  after `watch` returns, which the pinned Lute can
  (`.issues/lute/fs-watch-can-miss-a-change-made-right-after-it-returns.md`).
- On macOS, copying what `copyfile(3)` refuses (a folder, a socket) gives libuv's text of Apple's error where neoc gives
  the text of the error its own copy meets (`illegal operation on a directory`, `unknown error`); the error is
  raised in both.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, the argument checks worded as Lute words them, the calls on the blocking pool, the handles, the watch |
| `src/windows.rs` | libuv's Windows error wording, a table over numbers |
| `src/lib_tests.rs` | unit tests: the calls, each error in libuv's words, and the failures only the system causes, through seams |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario writes a Luau
script, runs it through the built `neoc` binary granted as a user grants it, and checks what it printed and its exit
status. Each expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run <file>`), apart
from the three watch scenarios, which the pinned Lute can hang on (a change made right after `watch` returns). A
scenario waits for the event it is about (a file, a callback), never for a length of time: the only waits in the
features end when the thing waited for has come, with a deadline that fails the scenario. They run in `neoc`'s
cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate. The unit
tests cover the variants the stories leave out and the failures only the system can cause.

```sh
# the unit tests
cargo test -p neoc-vm-lute-fs

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/fs/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-fs both neoc-vm-lute-fs
```
