---
type: story
importance: "Must have"
---

# Use a native module

As a core engineer, I want to `require` a Rust library I wrote, so that a business script can use platform code built on any Rust crate.

## Acceptance criteria

- With `package.cpath = "./target/release/lib?.dylib;./target/release/lib?.so;" .. package.cpath`, `require("my_lib")` opens `libmy_lib` from cargo's own output folder with no copy step.
- `require("a.b")` calls the entry `luaopen_a_b`; a hyphen in the name drops everything up to and including the first hyphen (`a.v1-b.c` calls `luaopen_b_c`).
- The all-in-one loader opens the library of the name's root (`a` for `a.b`) and calls `luaopen_a_b`; the permission for it is asked for the whole name (`a.b`).
- `package.loadlib(path, "luaopen_x")` opens one directly; `"*"` only links the library.
- A native library is allowed by its bare name (`--allow my_lib`, `"allow": ["my_lib"]`, or allow always at the prompt), and the prompt reads `native module my_lib (my_lib.dylib)`, the file as `package.cpath` named it with any leading `./` dropped.
- The permission is asked as the library is about to load, for `loadlib` too, under the same name as for `require`.
- The library's functions are ordinary mlua functions; a Rust panic is raised as a Lua error, not an abort.
- Through a Luau alias (decision 033, M6 of story 030): where a `.luau` file would resolve, so does a native library, named `<name>.so` (Linux) or `<name>.dylib` (macOS). With `.luaurc` `{ "aliases": { "libs": "./native" } }`, `require("@libs/my_lib")` loads `native/my_lib.<ext>`; with `{ "aliases": { "mine": "./native/my_lib" } }`, `require("@mine")` does.
- A relative path reaches it as it reaches a `.luau` file: `require("./native/my_lib")` from the requiring file's folder.
- It is granted by the library's own name, never the alias that reached it: `--allow my_lib` loads `@mine`, and `--allow mine` does not.
- A library the alias does not lead to is not found, said as for a missing `.luau` file, and no code of any library runs.
- A library built for another neoc is refused through an alias as through `package.cpath`, with both ABI strings, before any of its code runs; the file is read and checked as the permission is given.
- A name that a `.luau` or `.lua` file and a library both answer is ambiguous, as two Luau files are.
- `neoc compile` carries each granted library that the bundled scripts' literal `require` of a path or an alias reaches inside the app's folder, at that path, found by neoc's own resolver, as the executable will resolve it, with the `.luaurc` and `.config.luau` files that resolver reads on the way from each bundled file and each Luau file it reaches, up to the app's folder; a `.luaurc` the runtime cannot read is read so by compile too, and the executable fails there as `neoc run` does; the executable loads it the same way from any working directory, whatever `.luaurc` is there, never prompting, and a Luau file it reads from disk keeps the app's aliases. A grant also required by its bare name (or reached by no literal `require`) is found on `package.cpath` too, carried first, so the bare name reaches it; a grant reached only through aliases never looks there. A library built for another neoc is refused when compiling.

**Status today:** met 8-14 (feature `010-use-a-native-module`). An app archive reaching its libraries through an alias is the `.app.ntar`'s ([decision 041](../decisions/041-an-app-ships-as-one-ntar-per-target.md), story 034), not a folder's, `.zip`'s or `.tar.gz`'s, which reach a library they carry only through `package.cpath`. For 14, a name built at run time is not followed at compile time: such a library is looked for on `package.cpath` and reached at run time only by a `require` of its bare name (design 005). Met 1, 2, 3, 4, 5, 6, 7 (mlua's own behaviour; no neoc test covers it). `loadlib` is asked about under the name `require` uses: the file's name up to its first dot, without the `lib` cargo puts in front, so `libmy_lib.dylib` is `my_lib`. Corrected from the README: the prompt shows `(my_lib.dylib)`, not `(./my_lib.dylib)`.

## Notes

The grant is the bare name and never a file hash (decided): rebuilding your own module never re-prompts, and replacing the file inherits the trust.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
- Decision: [Native allow always records the module name only](../decisions/021-native-grants-record-the-name-only.md)
