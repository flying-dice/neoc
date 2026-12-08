# 2026-12-07 · A native library is required through an alias or a relative path

A native module (a Rust `.so` on Linux, `.dylib` on macOS, built with the module kit) is now a module of require-by-string, found where a `.luau` file would resolve (decision 033). A `.luaurc` alias or a `./` or `../` path reaches `<name>.so` or `<name>.dylib`, the one extension of the system neoc runs on. A library of the other system left beside it is not looked at.

- **The grant is the library's name**, not the alias or the path that reached it: the file's name up to its first dot, without a leading `lib`. `--allow my_lib` loads `@mine` below; `--allow mine` does not, and says `permission denied for module "my_lib"`.
- **The same name twice is ambiguous.** `native/my_lib.luau` beside `native/my_lib.so` fails with `could not resolve child component "my_lib" (ambiguous)`, as two Luau files would. Delete or rename one.
- **No `init`, no `lib` guessing.** A folder is not a library. A cargo-made `libmy_lib.dylib` is reached by naming it (`require("./target/release/libmy_lib")`, or an alias to that file); the name still strips the `lib`.
- **One file is one module**, however it was reached: a relative alias, an absolute alias and a symlink give one table and one `luaopen_` call.
- **A library built for another neoc is refused before any of its code runs**, with both ABI strings, as through `package.cpath`.
- **Only the file system.** A package (`neoc run app.zip`) never looks outside itself for a library, so a `codec.so` beside the archive neither loads nor makes the archive's `codec.luau` ambiguous. A library inside a package or a compiled executable is still reached by `package.cpath` after neoc extracts it; reaching it through an alias comes after v0.3.0. (Superseded for compiled executables on 2026-12-08: [an executable reaches the libraries it carries through an alias](../../native-modules/log/2026-12-08-libraries-ship-inside-compiled-executables.md).; for packages the same day: [the bare-name lookup is retired](../../native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md), and a package that holds a library is refused.)
- **Bare names through `package.cpath` are deprecated** (`require("my_lib")`). They still work for v0.3.0 and are retired after it: move to an alias or a path. (Superseded on 2026-12-08: [the bare-name lookup is retired](../../native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md).)

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature), the module spec's [standard `require.feature`](../../../crates/neoc-module-spec/features/require.feature), [design 004](../../../crates/neoc/requirements/designs/004-native-module-contract.md).

Start from the `hello_native` scaffold ([building a native module](../../extending-vm/neoc.md)). Cargo's own file `libhello_native.dylib` (`.so` on Linux) is named without its suffix, so the same lines work on both:

```sh
neoc init hello_native --kind rust-lib
cd hello_native
cargo build --release
echo '{ "aliases": { "libs": "./target/release", "mine": "./target/release/libhello_native" } }' > .luaurc
echo 'print(require("@libs/libhello_native") == require("@mine"), require("@mine").greet("alias"))' > main.luau
neoc run --no-prompt main.luau
# true	hello, alias
```

The scaffold's `neoc.json` allows `hello_native`, the library's name, which is what lets both aliases load. Rename that entry to `mine` and the run is refused with `permission denied for module "hello_native"`.
