# 2026-12-08 · A native library ships inside a compiled executable, reached through an alias

A compiled executable can carry a native module's library, and a script reaches it the way it reaches any module: through a `.luaurc` alias or a relative path. Before this, a compiled executable found a library it carried only through `package.cpath`.

- **A compiled executable carries what its literal `require`s reach.** For each library `neoc.json` grants, `neoc compile` follows each `require("@alias/...")` and `require("./...")` written as a string literal in the bundled scripts, inside the app's folder only. It carries the library at the path it reaches, along with the `.luaurc` and `.config.luau` files on the way from each bundled file, and each file a literal `./` path names, up to the app's folder, so the executable runs from any folder and a Luau file it reads from disk keeps the app's aliases.
- **Where it runs cannot redirect it.** The executable reads only the configuration files it carries, so a `.luaurc` in the folder it runs from cannot change where a shipped alias leads. Executables built before this, or by a script's `@neoc/compile`, read configuration and find libraries where they run, as they did.
- **Held to a package's limits.** What it carries counts against decision 014's limits (32 MiB, 2,000 files, 240-character paths), and each library is checked from the bytes carried, without being opened.
- **The grant and the ABI check are unchanged:** the library's own name, never the alias, and a library built for another neoc is refused when compiling.
- **Not followed:** aliases in `.config.luau`, and names built at run time (superseded for `.config.luau`: [compile resolves with the runtime's resolver](2026-12-08-compile-resolves-with-the-runtimes-resolver.md)). A grant required by its bare name, or reached by no literal `require`, is still found on the deprecated `package.cpath`, and reached at run time only by that bare name. (Superseded the same day: [the bare-name lookup is retired](2026-12-08-the-bare-name-lookup-is-retired.md), and `neoc compile` refuses such a grant.)
- **Not for packages.** A folder, `.zip` or `.tar.gz` run with `neoc run` still reaches a library it carries only through `package.cpath`: the `.app.ntar` is the only app archive that carries native libraries ([decision 041](../../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md)), and reaching them through an alias is its work. (Superseded the same day: [the bare-name lookup is retired](2026-12-08-the-bare-name-lookup-is-retired.md), and a package that carries a native library is refused.)

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature) (`@ac-14`), [story 010](../../../crates/neoc/requirements/stories/010-use-a-native-module.md), [design 005](../../../crates/neoc/requirements/designs/005-package-bundle-and-compile.md).

Example, with the `hello_native` scaffold built (`.so` on Linux, `.dylib` on macOS):

```sh
mkdir -p app/native
cp target/release/libhello_native.so app/native/hello_native.so
echo '{ "aliases": { "libs": "./native" } }' > app/.luaurc
echo '{ "allow": ["hello_native"] }' > app/neoc.json
echo 'print(require("@libs/hello_native").greet("executable"))' > app/main.luau
neoc compile app && (cd /tmp && "$OLDPWD/app/app")   # hello, executable
```
