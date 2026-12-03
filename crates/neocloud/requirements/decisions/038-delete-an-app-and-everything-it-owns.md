---
type: decision
decided_on: 2026-12-03
---

# Delete an app and everything it owns

Decided on the user's instruction ("fix all bugs, closing all gaps"), closing open question 24. An app is deleted for good with everything it owns: revisions, grants and history, secrets, logs, KV, its SQL schema and login, queues and dead letters, cache and its catalog source. Whoever holds the API token may do it, through the REST API, the command line, MCP or the console. It is refused while another live app has an exact, authorized reference to its resources or a historical required binding, unless forced.

## Rationale

Revoking every module only makes an app inert: its data, name and logs stayed forever. Refusing when a consumer names a particular shared resource protects existing consumers from an accidental deletion. Force deletion revokes subsequent access. A glob declares a range of possible providers and can tolerate any one provider's absence. [Let owners opt in to sharing](010-let-owners-opt-in-to-sharing.md)

## Related

- Story: [Delete an app](../stories/038-delete-an-app.md)
- Decision: [Let owners opt in to sharing](010-let-owners-opt-in-to-sharing.md)
- Decision: [Let MCP change grants, and log who did](037-let-mcp-change-grants-and-log-who-did.md)
