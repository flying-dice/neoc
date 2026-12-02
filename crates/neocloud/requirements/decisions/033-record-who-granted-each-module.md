---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Record who granted each module

Each grant stores who made it: `console`, `cli`, `dev`, `install` (accepting a release) or `migration`. A deploy names its grantor from that list. Revokes record no one, and MCP grants are stored as `console`.

## Rationale

A person can tell a developer's deploy from an operator's click. [Let MCP change grants, and log who did](037-let-mcp-change-grants-and-log-who-did.md) extends this to every change.

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
