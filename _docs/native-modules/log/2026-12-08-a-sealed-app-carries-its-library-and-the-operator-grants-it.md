# A sealed app carries its library and the operator grants it

**Observation.** A NeoCloud node admitted a sealed `.app.ntar` for its own target, stored it with its revision and loaded it on a fresh start and after its caches were deleted. The released `serde_yaml` library (`neoc-serde_yaml` 0.1.0, Linux x64) loaded only after the operator granted `serde_yaml` to the app that carried it; a sibling carrying the same bytes without the grant, and an app carrying none, could not load it. An archive for another target or ABI, or needing a module NeoCloud does not offer, was refused before any of its code ran.

**Conditions.** Linux x64 node, the library built for the node's ABI (`neoc-module/1 luau/740 mlua/0.12.2`), a built `neocloud` binary with embedded Postgres, the grant made through the API. Windows nodes take pure-Luau apps only; macOS and Linux arm64 nodes were not run.

**Consequence.** Deploy the sealed file as it is (`neocloud deploy <file>.app.ntar`, or the archive as the body of `POST /api/apps/<app>/deployments`), then grant the library by its file's name (`POST /api/apps/<app>/grants/hyper`). Nothing is granted by the deploy unless asked (`--grant`, `--grant-declared`). A cluster node of another target refuses the revision and says why in its log.

**Evidence.** [`crates/neocloud/tests/ntar_node.rs`](../../../crates/neocloud/tests/ntar_node.rs); the rules are in NeoCloud's [decision 042](../../../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md). It supersedes the "no native module on NeoCloud" state in [the bare-name lookup is retired](2026-12-08-the-bare-name-lookup-is-retired.md).
