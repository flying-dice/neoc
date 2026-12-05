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
- The host and each module link their own mlua, so each has its own array metatable. **Cutover requirement, not yet in the NeoC host:** before it runs a module's `luaopen_*`, the host stores the table its `Lua::array_metatable()` returns in the Lua registry with `set_named_registry_value("neoc.array_metatable", …)`. A module that must tell an empty array from an empty table treats a table as an array when its metatable is, by identity, either that entry or the module's own array metatable. When the entry is missing, the module uses its own marker only, so an empty array the host built reads as an empty table. The NeoC engine and native loader do not publish the entry yet, so a module loaded by the current CLI always gets that fallback, even with a matching ABI. The only implementation verified so far is the standalone TOML module's reference host ([`native/host` at 859281b](https://github.com/flying-dice/neoc-vnd-toml/blob/859281b/native/host/src/main.rs); contract in its [README](https://github.com/flying-dice/neoc-vnd-toml/blob/859281b/native/README.md)).
- The entry covers arrays going into a module. An empty array a module builds carries the module's own marker, so the host's serializer reads it as an empty table. A module that returns empty arrays should mark them with the published entry when it is present. The standalone TOML module at 859281b does not do this yet: in its reference host, decoding `ports = []` returns `{"ports":{}}`, while encoding `{"ports":[]}` gives `ports = []`.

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
