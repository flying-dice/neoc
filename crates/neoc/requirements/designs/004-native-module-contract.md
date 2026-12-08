---
type: design
---
# Native module contract

## API proposal

What a module author and a script author can rely on. Public unless marked.

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| Native module | Public | A shared library (`.so` or `.dylib`) with entry `luaopen_<name>`. |
| ABI string | Public | `neoc-module/<interface> luau/<release> mlua/<version>`, returned by the exported `neoc_module_abi`. It does not contain neoc's own version. |
| Module name | Public | One identifier shared by package name, `[lib]` name, the Rust function and the `require`. |
| Process state | **Private** | Whatever the library does inside the process; not constrained by neoc. |

### Entry points

| Export | Made by | Purpose |
|---|---|---|
| `luaopen_<name>` | `#[mlua::lua_module]` | Called by the loader with the module name. |
| `neoc_module_abi` | `neoc_module::abi!();` | Checked before `luaopen_` runs. |

### Naming rules

| Case | Entry called | Permission asked for |
|---|---|---|
| `require("my_lib")` | `luaopen_my_lib` | `my_lib` |
| `require("a.b")` | `luaopen_a_b` (all-in-one loader opens the library of `a`) | `a.b` |
| `require("a.v1-b.c")` | `luaopen_b_c` (the part up to and including the first hyphen is dropped) | `a.v1-b.c` |
| `package.loadlib("./libmy_lib.dylib", "luaopen_my_lib")` | the one named | the file's name up to its first dot, without a leading `lib`: `my_lib`, as `require` names it |

A name that contains `:`, `/` or `\` is never looked for as a library or a Luau file. Libraries are found by `package.cpath` (default `./?.so;./?.dylib`); in a package or executable the extraction folder is first, and a file cargo named `lib<name>.<ext>` is reached as `<name>` as well.

### Through a Luau alias (decision 033)

A native library is also a module of require-by-string, found wherever a `.luau` file would resolve. Choices made for M6 of story 030, each the simplest rule consistent with Luau's and Lute's:

| Question | Answer | Why |
|---|---|---|
| File name | `<name>.<ext>`, `<ext>` being this platform's alone (`so` on Linux, `dylib` on macOS; a leftover library of the other system is not a candidate), beside where `<name>.luau` and `<name>.lua` would be | One rule for Luau and native files. A cargo-made `lib<name>.<ext>` is reached by saying so (`require("./target/release/libmy_lib")`, or an alias to that file); no `lib` guessing. |
| `init` | No `init.<ext>`: a folder is not a library | A library's name is its file's; a folder's name would be a second way to name it. |
| Same name, several files | `my_lib.luau` and `my_lib.so` together are ambiguous, as two Luau files are | Luau's own rule; never a silent preference. |
| Library name | The file's name up to its first dot, without a leading `lib`: what `package.loadlib` and the `package.cpath` loaders call it | One name for the grant, the prompt and the entry point, however the file was reached. |
| Entry | `luaopen_<name>` by the rules above (dots become underscores, a hyphen drops what precedes it), called with the module's name | As for `package.cpath`. |
| Grant | The library name, never the alias or the path (decision 021); the prompt shows the file as the requirer named it | An alias can be repointed; the grant is for the code's identity. |
| Order | Resolve the file, ask the permission, read the file for `neoc_module_abi` and the ABI string without opening it, open it, compare again, call `luaopen_` | As for `package.cpath`: nothing that fails a check runs. |
| Cache | One module per real path of the file opened (canonicalised): a relative and an absolute alias to one file give one table and one `luaopen_` call; a permission error shows the path as the script wrote it | Luau keys a module by the file it resolves to. |
| Not found | Luau's error for a missing module | A library is not a special case of "not there". |
| Where | Where the source puts a library on the file system (`ModuleSource::library_file`): the file system's own path, or a library a compiled executable carries, extracted to neoc's cache and reached at its path in the app (design 005). A package (folder, `.zip`, `.tar.gz`) never looks outside itself, so a same-named `.so` beside it neither loads nor makes its `.luau` ambiguous; the libraries it carries are reached by `package.cpath` only, and through an alias only in an `.app.ntar` (decision 041) | The native loader opens files; an archive's own names must never become paths of the working directory. |
| No loader | An engine given no native loader (a host that forbids native code) never looks for a library: the name is not found | As for `package.cpath`. |

`package.cpath` bare names (`require("my_lib")`) still work for v0.3.0, deprecated, and are retired after it (NEOC-728). Decision 033 says there is no neoc-only search path, but retiring the lookup breaks every module repository, the kit and NeoCloud's `LUA_CPATH`, so it waits until each of them uses an alias.

### Failure behaviour

| Case | Result |
|---|---|
| Not built | `module 'x' not found`, listing each `package.cpath` file tried; when `x` was allowed by name it adds that it is probably a Rust module to build with `cargo build --release` in its crate. (`neoc compile` says the same.) |
| Cannot be opened | `native module x (file) cannot be opened: <reason>`. |
| ABI string differs | Refused: `native module x (file) was built for `<theirs>`, but this neoc is `<ours>`. Rebuild it against the neoc-module crate that matches this neoc`. |
| No `neoc_module_abi` | Refused: `is not a neoc module: it has no neoc_module_abi`, naming the ABI string this neoc expects. |
| No `luaopen_` for the name | `no module 'x' in file 'f'`, and the next loader is tried. |
| Windows | Not supported. |
| Not allowed | Prompt or refusal as for any module ([Permission prompt and refusal](001-permission-prompt-and-refusal.md)). |

The permission is asked first. Then the file is read, without being opened: it must export `neoc_module_abi` and carry an ABI string equal to this neoc's, or it is refused and none of its code runs (opening a library runs its load-time initialisers, so nothing that fails the check is opened). Then the file is opened, the string `neoc_module_abi()` returns is compared once more, and `luaopen_` is called.

### Constraints for authors

- `panic = "abort"` must not be set: mlua turns a Rust unwind into a Lua error.
- Return `LuaResult` from callbacks and do not `unwrap` in them.
- mlua's `send` and `async` features are unavailable in module mode: callbacks are plain and cannot hold a Lua value across threads.
- A library stays loaded until the process ends.

### Proposal

The ABI check is a fixed string compare today. Whether it should become a range is open question 14.

## Notes

The module is trusted by bare name; it has the process's full power. The same check (`open and compare`) is what an operator's start-up check of every library uses in NeoCloud.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Refuse a native module built for another neoc](../stories/011-refuse-a-native-module-built-for-another-neoc.md)
- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
- Decision: [Local Luau files need no permission; native libraries do](../decisions/005-trust-local-luau-files-but-not-native-libraries.md)
- Decision: [Let people bring native modules, checked for version](../decisions/007-let-people-bring-native-modules.md)
- Decision: [Support dynamic native modules on Linux and macOS only](../decisions/009-support-native-modules-on-linux-and-macos-only.md)
