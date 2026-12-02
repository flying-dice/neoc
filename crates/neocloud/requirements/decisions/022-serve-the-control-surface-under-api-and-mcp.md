---
type: decision
decided_on: 2026-12-02
---

# Serve controller APIs under `/api`, webhooks under `/api/webhooks`, MCP at `/mcp`

All controller APIs are under `/api`, webhooks under `/api/webhooks`, MCP at `/mcp`, the console at `/console/`, and apps at `/apps/<app>/`.

## Rationale

One prefix per surface so ingress rules and access policies are simple.

## Related

- Story: [Operate NeoCloud as an agent](../stories/030-operate-neocloud-as-an-agent.md)
- Story: [Deploy an app from a folder](../stories/003-deploy-an-app-from-a-folder.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
