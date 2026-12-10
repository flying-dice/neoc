---
type: story
importance: "Must have"
---

# Install by name

As someone managing neocloud apps, I want one CLI command and authenticated API to install a published app or add a Luau or native neoc dependency to an app, so that I can install by name.

## Acceptance criteria

- The install API requires the node's configured authentication. An authenticated request for an unknown name reports which name could not be resolved. The CLI exposes that same install operation.
- Installing a known app adds it from the existing configured release source. The CLI and API give the same outcome for the same request.
- Installing a known Luau or native package into an app uses its published artifacts. The server admits a new sealed revision, with the existing per-app grant policy. A failed install leaves the prior revision serving.
- If the revision active at admission differs from the revision the CLI read before preparing a dependency, the install reports a conflict and preserves the winning revision and its grants. Two different installs from the same base revision can activate only one of them. A configured app with no live revision can receive its first dependency revision.

The app name selects an existing per-app source and its newest stable release, including the catalogue's approval hold. With `--app APP`, the name selects a neoc package. The app author runs the command from the local app source directory or supplies `--dir DIR`. The client uses the node's reported target and the same `neoc install` and `neoc build` as standalone users. A successful resolve updates the local dependency files. Admission failure preserves the node's previous revision and grants.

An HTTP client may submit that same sealed revision with the package name and target app. The optional `base_revision` query parameter is the live revision observed before preparing the package, or an empty string when the app has no live revision. The CLI sends this condition. The server compares it while holding the app's database row lock and returns HTTP 409 if it changed. Omitting the condition retains unconditional admission for existing HTTP clients. Package resolution is the client's responsibility. Sending a package name alone identifies the missing archive. Installing into an unknown app fails without creating one.

**Status today:** All four criteria passed on Linux x64 using a local release host. The HTTP scenarios cover authentication, unknown names, damaged archives and preservation of grants and revisions. The CLI/API integration checks serve tagged Luau and native packages, verify native grants, and exercise configured catalogue installation. A first install with an empty base succeeded, two concurrent writes from its revision produced one activation and one 409, and a deployment during a real CLI install remained live.

## Related

- [Client command](../designs/009-command-line-and-node-settings.md)
- [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- [Add an app from releases](015-add-an-app-from-releases.md)
- [Deploy a sealed app](040-deploy-a-sealed-app.md)
- [CLI and API checks](../../../../spec/neocloud/test_041_install_by_name.luau)
