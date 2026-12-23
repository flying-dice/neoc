---
type: story
importance: "Must have"
---

# Use a native module

As a core engineer, I want to `require` a Rust library I wrote, so that a business script can use platform code built on any Rust crate.

## Acceptance criteria

- With `.luaurc` `{ "aliases": { "my_lib": "./target/release/libmy_lib" } }`, `require("@my_lib")` opens `libmy_lib.<ext>` from cargo's own output folder with no copy step, and calls `luaopen_my_lib`: the module is the file's name up to its first dot, without the `lib` cargo puts in front.
- A hyphen in the file's name drops everything up to and including the first hyphen from the entry (`v1-my_lib.<ext>` calls `luaopen_my_lib`); the permission is asked for the file's name (`v1-my_lib`).
- A native library is reached only through an alias or a relative path (decision 033): there is no `package.cpath`, no C or all-in-one loader, and neither `LUA_CPATH` nor a script that assigns `package.cpath` makes a library findable. A bare `require("my_lib")` that no Luau file answers fails as a missing module, and the error says how to migrate: `if 'my_lib' is a native library, it is not found by its bare name: add { "aliases": { "my_lib": "./path/to/libmy_lib" } } to the .luaurc of your project and require("@my_lib"), or require it by its relative path`.
- `package.loadlib(path, "luaopen_x")` opens one directly; `"*"` only links the library.
- A native library is allowed by its bare name (`--allow my_lib`, `"allow": ["my_lib"]`, or allow always at the prompt), and the prompt reads `native module my_lib (my_lib.dylib)`, the file as the script reached it with any leading `./` dropped.
- The permission is asked as the library is about to load, for `loadlib` too, under the same name as for `require`.
- The library's functions are ordinary mlua functions; a Rust panic is raised as a Lua error, not an abort.
- Through a Luau alias (decision 033, M6 of story 030): where a `.luau` file would resolve, so does a native library, named `<name>.so` (Linux) or `<name>.dylib` (macOS). With `.luaurc` `{ "aliases": { "libs": "./native" } }`, `require("@libs/my_lib")` loads `native/my_lib.<ext>`; with `{ "aliases": { "mine": "./native/my_lib" } }`, `require("@mine")` does.
- A relative path reaches it as it reaches a `.luau` file: `require("./native/my_lib")` from the requiring file's folder.
- It is granted by the library's own name, never the alias that reached it: `--allow my_lib` loads `@mine`, and `--allow mine` does not.
- A library the alias does not lead to is not found, said as for a missing `.luau` file, and no code of any library runs.
- A library built for another neoc is refused, with both ABI strings, before any of its code runs; the file is read and checked as the permission is given.
- A name that a `.luau` or `.lua` file and a library both answer is ambiguous, as two Luau files are.
- `neoc compile` carries each granted library that the bundled scripts' literal `require` of a path or an alias reaches inside the app's folder, at that path, found by neoc's own resolver, as the executable will resolve it, with the `.luaurc` and `.config.luau` files that resolver reads on the way from each bundled file and each Luau file it reaches, up to the app's folder; a `.luaurc` the runtime cannot read is read so by compile too, and the executable fails there as `neoc run` does; the executable loads it the same way from any working directory, whatever `.luaurc` is there, never prompting, and a Luau file it reads from disk keeps the app's aliases. A granted library that no literal `require` of a path or an alias reaches, built (one required by its bare name, by a name built at run time, not built yet, or not required at all), is refused with the same migration advice, and `LUA_CPATH` is never read. A library built for another neoc is refused when compiling.
- A package (a folder, `.zip` or `.tar.gz` run with `neoc run`) carries no native library: one that holds a `.so`, `.dylib` or `.dll` is refused before anything runs or is asked, naming the library and saying what to do instead (run the script from its folder with an alias or a relative path, or `neoc compile`; an app's native libraries will travel in its `.app.ntar`, NEOC-767). No grant brings it back, and nothing is extracted.
- A library a script loaded, by `require` or by `package.loadlib` (`"*"` included), stays loaded until the process ends: neoc never unloads it as it shuts down, when a worker thread may still have the library's code to run, and exits with the script's own status.
- A library's function can wait (for a socket, a timer, a queue): the thread that called it is suspended, the script's other threads go on, and any number of threads can wait at once ([design 010](../designs/010-native-modules-that-wait.md)).
- What waits is gone on with when the library wakes it, from any OS thread and however often, and is not looked at before, so it uses no CPU time while it waits.
- What the work fails with is raised as the library's other errors are: the same value, which a script can catch.
- Work whose thread is closed is let go of at once. A script that ends, fails or calls `process.exit` with work under way ends as it would without it, with its own status.
- A value that only one thread can wait for refuses a second with an error: no thread is left waiting for ever.
- Where a thread may not yield (a metamethod, a `table.sort` comparator) a call that has to wait raises `attempt to yield across metamethod/C-call boundary`, and the script can go on.
- A call that waits does so the same way wherever it is made: in the main script, in a coroutine the script made, and in a function that a library calls from its own threads. It gives its VM and its thread back until the work is ready ([decision 044](../decisions/044-one-way-to-wait.md)).
- A coroutine that a function called by a library made and left waiting goes on after that function has returned.
- neoc's own functions that wait (`task.wait`) can be called in a function that a library calls as a future.
- A Rust object that threads may share is one object for every thread that calls the script's functions, however a function reaches it: captured, or held by a Luau module it requires. A cache in a module is one cache ([decision 045](../decisions/045-a-module-goes-along-as-it-is.md)).
- A Luau module runs once. What it keeps in its own Lua variables and tables is each VM's own, and starts as it was when the function was moved.

**Status today:** 23-27 are proposed and met by a prototype (`neoc-vm-core`'s `moved` tests, `neoc-module`'s `moved` tests). 17-22 are proposed: a prototype meets them (feature `010-use-a-native-module`, `@ac-17` to `@ac-22`). Met 1-6 and 8-16 (feature `010-use-a-native-module`, `spec/neoc/test_010_use_a_native_module.luau`; that a library outlives its loader, for 16, is `crates/neoc-native/tests/stays_loaded.rs`). Criteria 1, 2, 3, 14 and 15 changed when the bare-name lookup through `package.cpath` and `LUA_CPATH` was retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728), breaking; [journal](../../../../_docs/native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md)): until then a package's library was reached through `package.cpath`, and compile looked there for a grant that no `require` of a path or an alias reached. For 14, a name built at run time is not followed at compile time (design 005). For 15, a package refused is the least surprising of the two choices: with no `package.cpath` and no aliases of its own (a package leaves its dot-files out), a library inside one could never load, so it is said before anything runs rather than at a `require` that fails later; an app archive that carries libraries is the `.app.ntar`'s ([decision 041](../decisions/041-an-app-ships-as-one-ntar-per-target.md), story 034). 7 is mlua's own behaviour (no neoc test covers it). `loadlib` is asked about under the name `require` uses: the file's name up to its first dot, without the `lib` cargo puts in front, so `libmy_lib.dylib` is `my_lib`.

## Notes

The grant is the bare name and never a file hash (decided): rebuilding your own module never re-prompts, and replacing the file inherits the trust.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
- Design: [Native modules that wait](../designs/010-native-modules-that-wait.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
- Decision: [Native allow always records the module name only](../decisions/021-native-grants-record-the-name-only.md)
