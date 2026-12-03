---
type: story
importance: "Must have"
---

# Decide on modules when I deploy directly

As an app developer, I want the manifest to propose modules and a person to decide, so that a deploy cannot give itself power.

## Acceptance criteria

- A direct deploy reports which declared modules were granted and which are pending.
- Without a grant request, newly declared modules stay pending and the app runs without them.
- `neocloud deploy --grant-declared` grants everything the manifest declares; on a terminal without it, the command asks.
- The Environment page shows the pending modules for the operator to grant.
- A deploy can also name modules to grant (`grant`) that the manifest does not declare.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) the answer has `granted` and `pending`. (2) the revision goes live; the app fails at the first `require` of a module it was not granted. (3) off a terminal it prints how to grant. (4) the Code page and the project card show them too.

## Notes

Over the API, `grant`, `grant_declared` and `granted_by` (`console`, `cli` or `dev`) carry the request; MCP `deploy_app` takes `grant` and `grant_declared`.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
