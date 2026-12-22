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
| `require("@my_lib")`, the alias leading to `./target/release/libmy_lib` | `luaopen_my_lib` | `my_lib` |
| `require("./native/v1-my_lib")` | `luaopen_my_lib` (the part up to and including the first hyphen is dropped) | `v1-my_lib` |
| `package.loadlib("./libmy_lib.dylib", "luaopen_my_lib")` | the one named | the file's name up to its first dot, without a leading `lib`: `my_lib`, as `require` names it |
| `require("my_lib")` | none: a bare name never reaches a library | none: the error says how to add the alias |

### Found through a Luau alias or a path (decision 033)

A native library is a module of require-by-string, found wherever a `.luau` file would resolve, and only there: there is no `package.cpath`, `LUA_CPATH` is not read, and neoc has no C or all-in-one loader (the bare-name lookup was retired in NEOC-728, breaking; an embedder's own libraries are the one exception, below). Choices made for M6 of story 030, each the simplest rule consistent with Luau's and Lute's:

| Question | Answer | Why |
|---|---|---|
| File name | `<name>.<ext>`, `<ext>` being this platform's alone (`so` on Linux, `dylib` on macOS; a leftover library of the other system is not a candidate), beside where `<name>.luau` and `<name>.lua` would be | One rule for Luau and native files. A cargo-made `lib<name>.<ext>` is reached by saying so (`require("./target/release/libmy_lib")`, or an alias to that file); no `lib` guessing. |
| `init` | No `init.<ext>`: a folder is not a library | A library's name is its file's; a folder's name would be a second way to name it. |
| Same name, several files | `my_lib.luau` and `my_lib.so` together are ambiguous, as two Luau files are | Luau's own rule; never a silent preference. |
| Library name | The file's name up to its first dot, without a leading `lib`: what `package.loadlib` calls it too | One name for the grant, the prompt and the entry point, however the file was reached. |
| Entry | `luaopen_<name>` by Lua's rules (dots become underscores, a hyphen drops what precedes it), called with the module's name | Lua 5.1's naming, which every mlua module already exports. |
| Grant | The library name, never the alias or the path (decision 021); the prompt shows the file as the requirer named it | An alias can be repointed; the grant is for the code's identity. |
| Order | Resolve the file, ask the permission, read the file for `neoc_module_abi` and the ABI string without opening it, open it, compare again, call `luaopen_` | Nothing that fails a check runs. |
| Cache | One module per real path of the file opened (canonicalised): a relative and an absolute alias to one file give one table and one `luaopen_` call; a permission error shows the path as the script wrote it | Luau keys a module by the file it resolves to. |
| Not found | Luau's error for a missing module | A library is not a special case of "not there". |
| Where | Where the source puts a library on the file system (`ModuleSource::library_file`): the file system's own path, or a library a compiled executable carries, extracted to neoc's cache and reached at its path in the app (design 005). A package (folder, `.zip`, `.tar.gz`) never looks outside itself, so a same-named `.so` beside it neither loads nor makes its `.luau` ambiguous, and it carries no library: `neoc run` refuses one that holds a `.so`, `.dylib` or `.dll` (an app archive that carries libraries is the `.app.ntar`, decision 041) | The native loader opens files; an archive's own names must never become paths of the working directory. |
| No loader | An engine given no native loader (a host that forbids native code) never looks for a library: the name is not found | Native code is the embedder's choice. |
| Bare name | `require("my_lib")` that no Luau file answers is a missing module; the error's last line says how to migrate: `if 'my_lib' is a native library, it is not found by its bare name: add { "aliases": { "my_lib": "./path/to/libmy_lib" } } to the .luaurc of your project and require("@my_lib"), or require it by its relative path`. Said only where libraries can load (an engine with a native loader) | Decision 033: one lookup. The v0.3.0 bare-name lookup through `package.cpath` and `LUA_CPATH` was retired in NEOC-728 (breaking); the advice is the migration. |
| No search path | There is no C or all-in-one loader and no library templates for any engine: not neoc's command line, a compiled executable, an embedder or a NeoCloud node. An embedder's libraries are reached by a path or an alias through its source's `library_file` | NEOC-728: one lookup everywhere. NeoCloud's operator-installed modules are retired with it, and NeoCloud loads none until an app carries its own in its `.app.ntar` (NEOC-768). |

### Failure behaviour

| Case | Result |
|---|---|
| Not built | Through an alias or a path: Luau's error for a missing module. By a bare name that is allowed: `module 'x' not found`, the alias advice above, and that it is probably a Rust module to build with `cargo build --release` in its crate. `neoc compile` names the file a literal `require` led to and says to build it, or, when none led to it, gives the alias advice. |
| Cannot be opened | `native module x (file) cannot be opened: <reason>`. |
| ABI string differs | Refused: `native module x (file) was built for `<theirs>`, but this neoc is `<ours>`. Rebuild it against the neoc-module crate that matches this neoc`. |
| No `neoc_module_abi` | Refused: `is not a neoc module: it has no neoc_module_abi`, naming the ABI string this neoc expects. |
| No `luaopen_` for the name | `no module 'x' in file 'f'`. |
| Windows | Not supported. |
| Not allowed | Prompt or refusal as for any module ([Permission prompt and refusal](001-permission-prompt-and-refusal.md)). |

The permission is asked first. Then the file is read, without being opened: it must export `neoc_module_abi` and carry an ABI string equal to this neoc's, or it is refused and none of its code runs (opening a library runs its load-time initialisers, so nothing that fails the check is opened). Then the file is opened, the string `neoc_module_abi()` returns is compared once more, and `luaopen_` is called.

### Constraints for authors

- `panic = "abort"` must not be set: mlua turns a Rust unwind into a Lua error.
- Return `LuaResult` from callbacks and do not `unwrap` in them.
- mlua's `send` and `async` features are unavailable in module mode: callbacks are plain and cannot hold a Lua value across threads. A function that waits is made with `neoc_module::wait` instead ([design 010](010-native-modules-that-wait.md)).
- A library stays loaded until the process ends.

### Proposal

The ABI check is a fixed string compare today. Whether it should become a range is open question 14.

## Notes

The module is trusted once it is granted; it has the process's full power. NeoCloud loads no native module today; when an app carries its own in its `.app.ntar` (NEOC-768), the same check (`open and compare`) applies to it.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Refuse a native module built for another neoc](../stories/011-refuse-a-native-module-built-for-another-neoc.md)
- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
- Decision: [Local Luau files need no permission; native libraries do](../decisions/005-trust-local-luau-files-but-not-native-libraries.md)
- Decision: [Let people bring native modules, checked for version](../decisions/007-let-people-bring-native-modules.md)
- Decision: [Support dynamic native modules on Linux and macOS only](../decisions/009-support-native-modules-on-linux-and-macos-only.md)
