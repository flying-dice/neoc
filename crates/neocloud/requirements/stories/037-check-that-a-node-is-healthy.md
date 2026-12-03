---
type: story
importance: "Must have"
---

# Check that a node is healthy

As a platform engineer, I want a health address and a description of how a node is set up, so that a load balancer can use it and I can see what the node is running with.

## Acceptance criteria

- `GET /api/healthz` answers 200 with the node's name when Postgres answers and 503 `postgres: …` when it does not, and needs no token.
- `GET /api/platform` reports the node's adapters per port, the modules on offer (platform, library, native), its limits and whether the API needs a token and secrets are encrypted.
- A node with no cluster key and a shared database (a cluster node) logs a loud warning at start, whatever it listens on (secrets stored as plain text); a single node makes its own key and has nothing to warn about. A node that listens beyond the loopback address logs a warning at start when it has no API token (the control API and MCP are open).
- The console and its files are served without a token; every control API route and MCP require the token when one is set.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (3) it still starts. (4) webhooks use their own secret URL.

## Notes

With no API token the control API is open on every route; the node warns only when it listens beyond loopback.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
