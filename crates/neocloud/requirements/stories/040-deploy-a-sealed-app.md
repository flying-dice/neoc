---
type: story
importance: "Must have"
---

# Deploy a sealed app

As an operator, I want to deploy an app as the one sealed `.app.ntar` its developer built for my node's target, so that exactly what was built and checked runs, with its own native library only when I grant it.

## Acceptance criteria

- A fresh pure-Luau `.app.ntar` for the node's target is admitted by `POST /api/apps/<app>/deployments` (the archive as the body) and by `neocloud deploy <file>.app.ntar [--app <name>]`, compressed or not, and is served. The revision records the archive's digest, target and ABI; the same app sent compressed is the same revision.
- An archive that is for another target or another native ABI, requires a built-in module NeoCloud does not offer, asks for a grant that is neither an offered module nor a library it carries, is damaged, or is not an `.app.ntar` is refused with 400 naming each cause, before any of its code runs: nothing is stored, listed, served or logged as loaded.
- Every node loads the stored archive, checked against the recorded digest. A cached copy that is not those bytes is replaced from the store, a restart or a cleared cache changes nothing, and a node that refuses the revision logs why and keeps serving the previous one.
- A library the archive carries (current ABI, for this target) loads only when the operator grants its name, which is its file's name without extension (`hyper` for `native/hyper.so`, say); a deploy grants nothing by itself. The grant is for that app: a sibling that carries the same bytes without the grant, and one that carries none, cannot load it, and a grant of a name the live revision does not carry is refused. Revoking the grant takes the library away.
- The app's files and aliases are the archive's: no file of the node is reachable by a path or an alias, `package.loadlib` opens no library but the app's own granted ones, and a node reads no `LUA_CPATH`.
- A folder, `.zip`, `.tar.gz` or bundle that holds a native library is still refused.
- What runs is what the archive says: the settings of a carried `neocloud.json` are the revision's, a caller's `ntar` (in a JSON deployment, a folder or a carried manifest) is refused, a node-local bundle that differs from the archive is not run, and a nested entry finds its neighbours and aliases.
- The persisted archive's digest is in the deploy answer, the revision view and the revision list, and is of the tar exactly as the shared reader verified it, whatever layout its label JSON has.
- `@std` is refused (a literal one at admission, any spelling at the call) while an app's own `@batteries` alias works; a `public/` file that is not text is served as its exact bytes.

**Status today:** criteria 1 to 6 met on Linux x64 (`crates/neocloud/tests/ntar_node.rs`, against a built node, with the A3 `serde_yaml` release as the carried library; the Hyper app's own run is the coordinator's). Windows nodes admit pure-Luau apps only ([decision 009](../../../neoc/requirements/decisions/009-support-native-modules-on-linux-and-macos-only.md)); macOS and Linux arm64 nodes are not exercised here.

## Notes

How to run it, and the limits, are in the test's header and [decision 042](../decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md). A carried `neocloud.json` gives the revision its crons, queues, variables, resources, `resource_allowlist` and exports, provided `neoc build` carries the file. A `public/` PNG is served byte for byte from the verified archive. The catalog also admits explicitly selected sealed release assets under [story 015](015-add-an-app-from-releases.md). MCP's direct `deploy_app` still takes the ordinary package forms. The console has no sealed-file upload or grant switch for a carried library.

## Related

- Decision: [Admit a sealed app before it runs, and grant its library by the file's name](../decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)
- Decision: [Native modules travel only in an app's `.app.ntar`](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)
- Story: [Install native modules on a node](014-install-native-modules-on-a-node.md)
- Story: [Start with no modules and grant what an app needs](011-start-with-no-modules-and-grant-what-an-app-needs.md)
- neoc: [Run an app archive](../../../neoc/requirements/stories/034-run-an-app-archive.md)
