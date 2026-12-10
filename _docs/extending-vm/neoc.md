# Building a native module for neoc

For a module that ships inside the runtime, use the [built-in module contribution template](../../crates/neoc/contributor-template/README.md). It includes the registration changes and an executable permission check.

The end-to-end guide, from scaffold to release, is [writing, testing and shipping a native module](../native-modules/neoc.md). This page keeps the reference details.

For helpers written in Luau, ship a Luau file and import it by its dotted name. When you need a native library, generate a Rust module with the neoc version that will load it. On Linux or macOS, starting in a directory where you want a new project:

```sh
neoc init hello_native --kind rust-lib
cd hello_native
cargo build --release
neoc run example.luau
```

The generated `.luaurc` names Cargo’s output as the alias `hello_native` (`./target/release/libhello_native`), and `example.luau` requires `@hello_native`. A library is reached only through an alias or a path ([how](../require-uri/neoc.md)); a bare `require("hello_native")` finds no library ([journal](../native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md)). A library is granted by its own name, never the alias. The scaffold has one pin, `neoc-module`, which brings the mlua and mlua-ir this neoc builds with, and writes the API as a module repository does: `#[mlua_ir::module("hello_native")] mod api { ... }`, then `neoc_module::module!(hello_native, api)`, which makes the entry point and the ABI marker. It also writes a project grant. Keep the library name, the name in `module!` and the require name in agreement. [Write it](../../crates/neoc-module/README.md#write-it) · [neoc-module-template](https://github.com/flying-dice/neoc-module-template) Dynamic Luau modules currently support Linux and macOS.

To test the module, use the `neoc` binary of a release; the module needs no test host of its own. `neoc module check target/release/libhello_native.dylib` reads the library without running it, then prints the ABI it was built for or says why this neoc would refuse it. `neoc run --no-prompt --allow hello_native tests/codec.luau` runs a test script against it, one script per run with neoc's flags before it (a shell loop runs them all). In-memory `@neoc/io` streams (`io.from_string`, `io.buffer`) can be passed to a module's reader and writer arguments, and `@neoc/time.monotonic_ns()` times loops. Pin `neoc-module` to the release tag of the binary you test with: a scaffold made by a release neoc already does, and one made by a development build pins its commit, which must be pushed before it builds. For development, the module kit image `ghcr.io/flying-dice/neoc-module-kit:<version>` specs, benches against OpenResty, profiles and holds two 100% line-coverage gates; in CI, `native-module-ci.yml` runs it on Linux and the release binaries on macOS, and `native-module-release.yml` packages the module. Pin one NeoC version for the kit, `neoc-module` and the workflows: the tools refuse a mismatch. [A module repository](../../crates/neoc-module/README.md#a-module-repository) [How-to](../../crates/neoc-module/README.md#test-it-with-a-released-neoc) · [Journal: the released neoc as test host](log/2026-12-05-test-native-modules-with-the-released-neoc.md)

neoc and the module each link their own copy of mlua. To recognise an empty array from neoc (for example, from `@neoc/json`'s `to_table`), compare its metatable with the one neoc publishes under `neoc.array_metatable`.

When distributing a native extension, choose the artifact for the user’s OS, architecture and runtime ABI. A native grant follows the module name across rebuilds, so users must also trust whoever can replace the library at that path.

If you are embedding neoc in a Rust application, you can extend the host at the loader boundary. Choose the built-ins to offer, provide a source for Luau files and supply the permission policy. Native loading requires a native loader supplied by the host. Workers inherit these choices. [Embedding contract](../../crates/neoc/requirements/stories/019-embed-the-runtime.md)

[Journal: a scaffold pins a tag or says to push](log/2026-12-07-a-scaffold-pins-a-tag-or-says-to-push.md) · [Journal: the vendor modules left neoc](log/2026-12-06-vendor-modules-left-neoc.md) · [Journal: source repositories and runtime loading](log/2026-12-04-native-code-has-two-installation-steps.md) · [Native module contract](../../crates/neoc/requirements/designs/004-native-module-contract.md)
