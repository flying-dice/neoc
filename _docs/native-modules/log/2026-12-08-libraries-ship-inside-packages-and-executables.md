# 2026-12-08 · A native library ships inside a package or a compiled executable, reached through an alias

A package (a folder, a `.zip` or a `.tar.gz` run with `neoc run`) or a compiled executable can carry a native module's library, and a script reaches it the way it reaches any module: through a `.luaurc` alias or a relative path. Before this, only `package.cpath` found a library inside a package, and only after neoc extracted it.

- **Packages now carry their `.luaurc` and `.config.luau`.** Packages used to leave out every dot-file, so a package's aliases led nowhere. Luau's two configuration files are now kept, except inside a hidden folder (`.git/.luaurc` is still left out).
- **A package reaches only what it carries.** The library is extracted to neoc's cache (`~/.cache/neoc/native/<sha256>/`) and opened there, so an alias or a path inside the package reaches it at its path in the package. An alias that climbs out of the package (`"../native"`) finds nothing, even where a library of that name sits on disk.
- **The grant and the ABI check are unchanged:** the library's own name, never the alias, and a library built for another neoc is refused before any of its code runs.
- **A compiled executable carries what its literal `require`s reach.** For each library `neoc.json` grants, `neoc compile` follows each `require("@alias/...")` and `require("./...")` written as a string literal in the bundled scripts. The library is carried at the path it reaches, along with the `.luaurc` files read on the way, so the executable runs from any folder. Aliases in `.config.luau`, and names built at run time, are not followed: such a library is looked for on the deprecated `package.cpath`.

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature) (`@ac-14` to `@ac-16`), [story 010](../../../crates/neoc/requirements/stories/010-use-a-native-module.md), [design 004](../../../crates/neoc/requirements/designs/004-native-module-contract.md).

Example, with the `hello_native` scaffold built (`.so` on Linux, `.dylib` on macOS):

```sh
mkdir -p app/native
cp target/release/libhello_native.so app/native/hello_native.so
echo '{ "aliases": { "libs": "./native" } }' > app/.luaurc
echo '{ "allow": ["hello_native"] }' > app/neoc.json
echo 'print(require("@libs/hello_native").greet("package"))' > app/main.luau
neoc run --no-prompt app            # hello, package
neoc compile app && (cd /tmp && "$OLDPWD/app/app")   # hello, package
```
