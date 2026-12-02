---
type: decision
decided_on: 2026-12-02
---

# Let owners opt in to sharing

An app owns named KV namespaces, queues and SQL databases. A resource is private unless the owner shares it with `*` or named apps, optionally read-only. Others use it through `bindings`, checked at the binder's deploy and again at load, and revoked when the owner deploys.

## Rationale

Same model as Cloudflare bindings: access is explicit on both sides.

## Related

- Story: [Share a resource and bind to another app's](../stories/020-share-a-resource-and-bind-to-another-app-s.md)
- Story: [Let apps register in the desktop](../stories/034-let-apps-register-in-the-desktop.md)
- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
