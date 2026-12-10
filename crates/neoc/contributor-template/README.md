# Contribute an @neoc built-in

From the root of a development checkout, apply the [reference module](greeting.patch) and run its [permission check](greeting.feature).

```sh
git apply crates/neoc/contributor-template/greeting.patch
cargo test -p neoc --test features -- --input "$PWD/crates/neoc/contributor-template/greeting.feature"
```

The patch creates the `neoc-vm-lib-greeting` crate. Its `#[mlua_ir::module("@neoc/greeting")]` registers the module's Rust functions and their types. The workspace dependency, the dependency of `neoc-vm`, and the re-export in `crates/neoc-vm/src/modules/mod.rs` link it into the binary. The test runs the same script twice and checks the refusal and the granted result.

To contribute your own module, rename the crate, dependency, re-export and public name together. Replace `hello` with the API in your story. Move its feature under the new crate's `features/`, link the story and check both the result and the refusal. Commit the updated Cargo lockfile and regenerate the [Luau declarations](../../../_docs/types/neoc.md) with `NEOC_REGENERATE=1 cargo test -p neoc-types --lib`. Document what a script gains by granting the module in the [built-in catalogue](../requirements/designs/006-built-in-module-catalogue.md).
