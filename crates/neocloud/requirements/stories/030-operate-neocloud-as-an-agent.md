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

**Status today:** criteria 1, 2, 3, 4, 5 met. 36 tools cover every operation of the REST API except a package body for a deploy: apps (list, projects, init from a template, delete, deploy, rollback, invoke), revisions and their bundles, releases and sources (add, remove, sync, deploy, accept), grants (list, replace, add, revoke, history), secrets, KV (list and delete), SQL, queues, logs, and adapters (list, install, toggle, remove). Every tool that changes something names the app in its answer; an unknown tool names the tools that exist. Criterion 4: `grant_module`, `revoke_module`, `set_grants`, `accept_release`, the grants of `deploy_app` and `rollback_app` with `accept` are recorded as `mcp`, in the app's log and in its grant history, which the console shows (`spec/neocloud/test_030_mcp.py`).

Evidence from the code: (1) protocol versions 2025-11-25, 2025-06-18 and 2025-03-26; tools only.

## Notes

From the code: MCP records its grants, revokes and acceptances as `mcp` ([Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)); the REST API and the console record `console`, `cli` or `dev` as the caller says, and an accepted release from the console as `install`. There are 36 tools; the README lists them. Installing an adapter through MCP runs code on the platform, as it does through the REST API: it needs the same token.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)
