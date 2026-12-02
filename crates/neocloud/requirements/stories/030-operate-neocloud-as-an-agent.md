---
type: story
importance: "Must have"
---

# Operate NeoCloud as an agent

As an agent, I want to list, deploy, grant, accept and inspect through MCP, so that I can do what an operator can through a tool call.

## Acceptance criteria

- `/mcp` answers tool calls over stateless JSON-RPC with the same token as the API.
- Each operation in the [API and MCP proposal](../designs/002-control-api-and-mcp.md) is available as a tool with the same refusals as the API.
- A tool that changes something names the app and what changed in its result.
- A grant, revoke or acceptance made through MCP is recorded as made by `mcp`, in the app's log and per app in the console.
- An error says what to do next.

**Status today:** criterion 1 met; criterion 2 partly met (24 tools cover deploys, rollback, grants, releases, secrets, KV, SQL, queues, logs, invoke and adapter listing; there is no tool to add, change or remove a source, install or toggle an adapter, create from a template, or list projects); criterion 3 partly met (deploys and rollbacks do; `set_secret`, `redrive_dead_letters` and the grant tools answer without the app's name); criterion 5 partly met (refusals from the operations do; protocol errors (`Unknown tool`) do not); criterion 4 not met (decided by the user on 2026-12-02; today MCP grants are recorded as `console` and acceptances as `install`, and the console shows no history).

Evidence from the code: (1) protocol versions 2025-11-25, 2025-06-18 and 2025-03-26; tools only.

## Notes

From the code: MCP records a grant it makes as granted by `console`, the same as a person clicking in the console, and `accept_release` as `install`; an agent's grants cannot be told from a person's, which [Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md) changes. The README and the handover count 20 tools; there are 24.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)
