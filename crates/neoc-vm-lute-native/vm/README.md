# neoc-vm-lute-vm: `@lute/vm`

Lute's `@lute/vm` module for neoc: `vm.create(path)` starts a child VM, requires the module at `path` in it, and returns a
table with one function for each function the module exported under a string key. A call of one of them copies its
arguments into the child, runs the function there and answers with the arguments and then the results. A script loads
it with `require("@lute/vm")` once it is granted (`neoc run --allow @lute/vm`, `NEOC_ALLOW`, `neoc.json` or `-A`). The
grant trusts the script with everything the module can do, which is running other modules in VMs of their own, each
with the grants of the script that started it and never more
([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/vm.luau`: the API (`create`).
- `lute/vm/src/vm.cpp`: the library table, made read-only.
- `lute/vm/src/spawn.cpp`: the behaviour, which wins where it differs from the definitions: `lua_spawn` (the path read
  as `luaL_checkstring`, the module required in a new runtime from the calling chunk, the error messages),
  `copyLuauObject` (what crosses and how), `crossVmMarshall` (a call: copy in, run on a new thread of the child, resume
  the caller with what is left on its stack).

Where Lute has a bug, neoc keeps its own behaviour and logs the bug in `.issues/lute/`:

- a call of a child's function can end the run early (`a-child-vm-call-can-end-the-run-early`), so each scenario that
  calls one is tagged `@lute-bug` and runs neoc alone, held to the text recorded from Lute's complete runs;
- a table nested more than a few dozen levels, or one that holds itself, crashes Lute's copy
  (`copying-a-deeply-nested-table-between-vms-crashes`);
- a child's function that returns what cannot be copied aborts Lute
  (`a-child-function-that-returns-what-cannot-be-copied-aborts-lute`);
- a child's function that raises or waits is never answered (`a-child-function-that-raises-or-waits-never-answers`);
  neoc answers it, and the scenarios for that are `@neoc-only`.

Where neoc differs, the source says so beside the code and story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`): a module that returns nothing is "not a table"
where Lute's `require` says it must return a value, and a module that raises a table reads `unknown error while running
module` without Lute's frames, because neoc's `require` answers `true` for the one and hands the table through for the
other.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, `create`, the copy between VMs (`pack`, `unpack`), the child's main loop and the Luau that requires the module and words its failures as Lute's `require` does |
| `src/lib_tests.rs` | unit tests: the child's grants and read-only built-ins, each way a load or a call fails, the limits of a copy, a child that cannot be built, one that stops, one that reports to its parent's log |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

The child is a separate engine, built as a `@neoc/thread` worker is (the grants of the parent, never more, and read-only
built-ins exactly when the parent's are) and run on the same tokio runtime. It shares no state with the parent: its
globals, its `require` cache and its modules are its own.

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau script
through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status. Each
expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run <file>`). They run in `neoc`'s
cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate. The unit
tests cover what the binary cannot be put in from outside (an engine that cannot build a child, no runtime to run one
on, a child that stops or fails once it has started, a parent's log sink) and the variants the stories leave out.

```sh
# the unit tests
cargo test -p neoc-vm-lute-vm

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/vm/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-vm both neoc-vm-lute-vm
```
