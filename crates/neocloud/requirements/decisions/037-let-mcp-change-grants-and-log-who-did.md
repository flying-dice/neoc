---
type: decision
decided_on: 2026-12-02
---

# Let MCP change grants, and log who did

Decided by the user. MCP may grant modules, revoke them and accept held releases, but every such change is logged with who or what made it (`mcp`, `console`, `cli`, `dev`) and is visible in the console, per app.

## Rationale

An agent is as trusted as the token it holds, so the safeguard is that nobody can mistake its changes for a person's. MCP changes are recorded as `mcp`, and the Environment page lists every change with its author.

## Related

- Story: [Operate NeoCloud as an agent](../stories/030-operate-neocloud-as-an-agent.md)
- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
