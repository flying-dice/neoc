---
type: decision
decided_on: 2026-12-03
---

# Delete an app and everything it owns

Decided on the user's instruction ("fix all bugs, closing all gaps"), closing open question 24. An app is deleted for good with everything it owns: revisions, grants and history, secrets, logs, KV, its SQL schema and login, queues and dead letters, cache and its catalog source. Whoever holds the API token may do it, through the REST API, the command line, MCP or the console. It is refused while other apps bind resources it shares, unless forced.

## Rationale

Revoking every module only makes an app inert: its data, name and logs stayed forever. Refusing while others bind it follows the sharing rules ([Let owners opt in to sharing](010-let-owners-opt-in-to-sharing.md)): an owner can't pull a resource from under a binder by accident; `force` is the deliberate way. The binders then fail when they use the binding, with the reason, as when an owner stops sharing. Only required bindings count: an optional one already tolerates the owner's absence.

## Related

- Story: [Delete an app](../stories/038-delete-an-app.md)
- Decision: [Let owners opt in to sharing](010-let-owners-opt-in-to-sharing.md)
- Decision: [Let MCP change grants, and log who did](037-let-mcp-change-grants-and-log-who-did.md)
