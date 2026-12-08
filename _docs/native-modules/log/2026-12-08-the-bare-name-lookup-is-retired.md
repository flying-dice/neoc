# 2026-12-08 · The bare-name lookup of a native library is retired

neoc no longer finds a native library by its bare name, and a NeoCloud node no longer installs native modules from its `LUA_CPATH`. `require("my_lib")` never loads `my_lib.so` (or `libmy_lib.dylib`), whatever `LUA_CPATH` says, and there is no `package.cpath` to assign: `#package.loaders` is 2 (preload, then Luau files on `package.path`). A library is reached only as decision 033 has it, through a `.luaurc` alias or a relative path, where a `.luau` file would resolve. This is a breaking change from v0.3.0, where the bare name still worked and was marked deprecated ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)).

- **Conditions.** `neoc run` of a script, `neoc compile`, every compiled executable, every embedder of `neoc-vm`, and every NeoCloud node. The grant (the library's own name, never the alias) and the ABI check are unchanged.
- **The error says how to move.** A bare name that finds nothing ends with: `if 'my_lib' is a native library, it is not found by its bare name: add { "aliases": { "my_lib": "./path/to/libmy_lib" } } to the .luaurc of your project and require("@my_lib"), or require it by its relative path (require("./path/to/libmy_lib"))`. It is added only where native modules can load.
- **`neoc compile` refuses what only a bare name would reach.** A library `neoc.json` grants that no literal `require` of a path or an alias reaches (required by its bare name, by a name built at run time, not built yet, or not at all) stops the build with the same advice, or "take it out of `allow`". `LUA_CPATH` is never read.
- **A package carries no native library.** A folder, `.zip` or `.tar.gz` run with `neoc run` that holds a `.so`, `.dylib` or `.dll` is refused before anything runs or is asked, naming the library: with no `package.cpath` and no `.luaurc` of its own (a package leaves its dot-files out), nothing could reach it. Run the script from its folder (`neoc run main.luau`, where its alias reaches the library) or compile it; an app's native libraries will travel in its `.app.ntar` (decision 041, [NEOC-767](https://flying-dice.atlassian.net/browse/NEOC-767)).
- **NeoCloud loads no native module for now.** A node reads no `LUA_CPATH` (one started with it set logs `LUA_CPATH is set but no longer read`), offers no native module, refuses a grant of one, and an app VM has no native loader, so neither a bare name, a `package.cpath` of the app's own, nor `package.loadlib` loads a library. The owner accepted that NeoCloud apps cannot load native modules until an app carries them in its `.app.ntar` ([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)); there is no operator install, no fallback and no fetch at run time. NeoCloud's decision 014 (install by operator only) is superseded by its decision 040.
- **Scaffolds and tools moved.** `neoc init --kind rust-lib` and `app-rust` write a `.luaurc` naming cargo's output as the alias `@<module>`. The module kit installs a library where its alias leads and writes that alias; `neoc-module-spec`'s standard `require.feature` requires `@<module>` and checks that a bare name, even with `LUA_CPATH` naming the library's folder, finds nothing and gives the advice.
- **Embedders.** `PackageConfig::lua_cpath`, `PackageConfig::cpath_first`, `PackageConfig::cpath()` and `resolve::DEFAULT_CPATH` are gone, with nothing in their place: an embedder's native libraries are reached through its `ModuleSource::library_file`, by a path or an alias.

Practical consequence: a script with `package.cpath = "./target/release/lib?.so;" .. package.cpath` and `require("my_lib")` now fails. Replace both lines with a `.luaurc` alias and `require("@my_lib")`.

This supersedes the deprecation notes in [native libraries are required through aliases](../../require-uri/log/2026-12-07-native-libraries-are-required-through-aliases.md), the bare-name fallback and the package note in [libraries ship inside compiled executables](2026-12-08-libraries-ship-inside-compiled-executables.md), and the operator install in [installing a native module on NeoCloud](../../extending-vm/neocloud.md).

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature) (`@ac-3`, `@ac-14`, `@ac-15`), [story 010](../../../crates/neoc/requirements/stories/010-use-a-native-module.md), [design 004](../../../crates/neoc/requirements/designs/004-native-module-contract.md), [decision 033](../../../crates/neoc/requirements/decisions/033-native-modules-are-required-through-luau-aliases.md), [NeoCloud story 014](../../../crates/neocloud/requirements/stories/014-install-native-modules-on-a-node.md) and [`spec/neocloud/test_014_native_modules.luau`](../../../spec/neocloud/test_014_native_modules.luau).

Example, with the `hello_native` scaffold built (`.so` on Linux, `.dylib` on macOS):

```sh
neoc init hello_native --kind rust-lib && cd hello_native
cargo build --release
neoc run example.luau                                   # hello, world ... (through @hello_native)
echo 'require("hello_native")' > bare.luau
LUA_CPATH='./target/release/lib?.so' neoc run --no-prompt bare.luau   # fails, naming the alias to add
```
