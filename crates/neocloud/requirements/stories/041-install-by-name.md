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

The app name selects an existing per-app source and its newest stable release, including the catalogue's approval hold. With `--app APP`, the name selects a neoc package. The app author runs the command from the local app source directory or supplies `--dir DIR`. The client uses the node's reported target and the same `neoc install` and `neoc build` as standalone users. A successful resolve updates the local dependency files. Admission failure preserves the node's previous revision and grants.

An HTTP client may submit that same sealed revision with the package name and target app. Package resolution is the client's responsibility. Sending a package name alone identifies the missing archive. Installing into an unknown app fails without creating one.

**Status today:** All three criteria passed on Linux x64 using a local release host. The HTTP scenarios cover authentication, unknown names, damaged archives and preservation of grants and revisions. The CLI/API integration checks serve both a tagged Luau package and a native release, verify the native grant, and exercise configured catalogue installation.

## Related

- [Client command](../designs/009-command-line-and-node-settings.md)
- [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- [Add an app from releases](015-add-an-app-from-releases.md)
- [Deploy a sealed app](040-deploy-a-sealed-app.md)
- [CLI and API checks](../../../../spec/neocloud/test_041_install_by_name.luau)
