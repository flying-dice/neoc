# Contribute a NeoCloud platform module

From the root of a development checkout, apply the [reference module](greeting.patch) and run its [app permission check](greeting.feature) on disposable nodes. The [Karate launcher](../features/run.sh) builds NeoCloud and runs the HTTP scenario.

```sh
git apply crates/neocloud/contributor-template/greeting.patch
crates/neocloud/features/run.sh crates/neocloud/contributor-template/greeting.feature
```

The patch adds a sandbox module with `#[mlua_ir::module("neocloud:greeting")]`, includes it in the sandbox's `modules/mod.rs` and `PLATFORM` list, and adds a description to the domain's `apis::OFFERED`. An app can request it as `@neocloud/greeting`. The test deploys a handler, observes its permission error, grants the module through the control API and calls the handler again.

To adapt the template, rename the source file, module declaration, registration and catalogue entry together. Put app-specific state behind the sandbox's existing app context. Replace the greeting with your API, put its scenario in `crates/neocloud/features/` and record the capability the operator grants. Document the API for app authors. The editor package currently covers the offered `@neoc/*` modules. [App type definitions](../../../_docs/types/neocloud.md)
