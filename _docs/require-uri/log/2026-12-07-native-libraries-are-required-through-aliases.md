# 2026-12-07 · A native library is required through an alias or a relative path

A native module (a Rust `.so` on Linux, `.dylib` on macOS, built with the module kit) is now a module of require-by-string, found where a `.luau` file would resolve (decision 033). A `.luaurc` alias or a `./` or `../` path reaches `<name>.so` or `<name>.dylib`, the one extension of the system neoc runs on. A library of the other system left beside it is not looked at.

- **The grant is the library's name**, not the alias or the path that reached it: the file's name up to its first dot, without a leading `lib`. `--allow my_lib` loads `@mine` below; `--allow mine` does not, and says `permission denied for module "my_lib"`.
- **The same name twice is ambiguous.** `native/my_lib.luau` beside `native/my_lib.so` fails with `could not resolve child component "my_lib" (ambiguous)`, as two Luau files would. Delete or rename one.
- **No `init`, no `lib` guessing.** A folder is not a library. A cargo-made `libmy_lib.dylib` is reached by naming it (`require("./target/release/libmy_lib")`, or an alias to that file); the name still strips the `lib`.
- **One file is one module**, however it was reached: a relative alias, an absolute alias and a symlink give one table and one `luaopen_` call.
- **A library built for another neoc is refused before any of its code runs**, with both ABI strings, as through `package.cpath`.
- **Only the file system.** A package (`neoc run app.zip`) never looks outside itself for a library, so a `codec.so` beside the archive neither loads nor makes the archive's `codec.luau` ambiguous. A library inside a package or a compiled executable is still reached by `package.cpath` after neoc extracts it; reaching it through an alias comes later (NEOC-729).
- **Bare names through `package.cpath` are deprecated** (`require("my_lib")`). They still work for v0.3.0 and are retired after it (NEOC-728): move to an alias or a path.

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature), the module spec's [standard `require.feature`](../../../crates/neoc-module-spec/features/require.feature), [design 004](../../../crates/neoc/requirements/designs/004-native-module-contract.md).

```sh
mkdir -p /tmp/native-alias/native && cd /tmp/native-alias
cp path/to/target/release/libmy_lib.dylib native/my_lib.dylib   # .so on Linux
echo '{ "aliases": { "libs": "./native", "mine": "./native/my_lib" } }' > .luaurc
echo 'print(require("@libs/my_lib") == require("@mine"))' > main.luau
neoc run --no-prompt --allow my_lib main.luau
# true
neoc run --no-prompt --allow mine main.luau
# permission denied for module "my_lib"
```
