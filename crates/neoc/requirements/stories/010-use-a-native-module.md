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

**Status today:** met 1, 2, 3, 4, 5, 6, 7 (mlua's own behaviour; no neoc test covers it). `loadlib` is asked about under the name `require` uses: the file's name up to its first dot, without the `lib` cargo puts in front, so `libmy_lib.dylib` is `my_lib`. Corrected from the README: the prompt shows `(my_lib.dylib)`, not `(./my_lib.dylib)`.

## Notes

The grant is the bare name and never a file hash (decided): rebuilding your own module never re-prompts, and replacing the file inherits the trust.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
- Decision: [Native allow always records the module name only](../decisions/021-native-grants-record-the-name-only.md)
