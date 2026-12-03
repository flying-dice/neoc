---
type: decision
decided_on: 2026-12-02
---

# Let owners opt in to sharing

A provider owns its KV namespaces, SQL databases, declared queues and exported functions. The provider's manifest declares which other apps may use each resource with `share`. KV and SQL can also be shared read-only.

[NEOC-582](https://flying-dice.atlassian.net/browse/NEOC-582) replaces named bindings with canonical URIs and a consumer-side `resource_allowlist`. Authorization happens at import and when a handle or imported function is used. Provider availability and permissions can change between calls.

## Rationale

Both participants opt in. A consumer can grant permission to a pattern before matching providers exist, and the owner remains in control of each resource.

## Related

- Story: [Share resources and import them by URI](../stories/020-share-a-resource-and-bind-to-another-app-s.md)
- Story: [Let apps register in the desktop](../stories/034-let-apps-register-in-the-desktop.md)
- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
