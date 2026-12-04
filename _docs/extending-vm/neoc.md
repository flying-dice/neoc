# Building a native module for neoc

For helpers written in Luau, ship a Luau file and import it by its dotted name. When you need a native library, generate a Rust module with the neoc version that will load it. On Linux or macOS, starting in a directory where you want a new project:

```sh
neoc init hello_native --kind rust-lib
cd hello_native
cargo build --release
neoc run example.luau
```

The generated example puts Cargo’s release directory on `package.cpath` and imports `hello_native`. The scaffold includes the matching SDK and mlua version, the module entry point, an ABI marker and a project grant. Keep the library name, entry point and require name in agreement. Dynamic Luau modules currently support Linux and macOS.

When distributing a native extension, choose the artifact for the user’s OS, architecture and runtime ABI. A native grant follows the module name across rebuilds, so users must also trust whoever can replace the library at that path.

If you are embedding neoc in a Rust application, you can extend the host at the loader boundary. Choose the built-ins to offer, provide a source for Luau files and supply the permission policy. Native loading requires a native loader supplied by the host. Workers inherit these choices. [Embedding contract](../../crates/neoc/requirements/stories/019-embed-the-runtime.md)

[Journal: source repositories and runtime loading](log/2026-12-04-native-code-has-two-installation-steps.md) · [Native module contract](../../crates/neoc/requirements/designs/004-native-module-contract.md)
