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

The initial HTTP scenarios use the provisional `POST /api/installs` route with a `name` and optional target `app`. The [CLI and API release scenarios](../../../../spec/neocloud/test_041_install_by_name.luau) use the existing source fixture to configure two independent app names. Package dependency scenarios follow the [plan's lookup and sealing decisions](../../../../plans/package-management-and-creation.md#open-decisions).

## Related

- [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- [Add an app from releases](015-add-an-app-from-releases.md)
- [Deploy a sealed app](040-deploy-a-sealed-app.md)
