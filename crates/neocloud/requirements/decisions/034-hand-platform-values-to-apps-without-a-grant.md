---
type: decision
decided_on: 2026-12-02
---

# Hand platform values to apps without a grant

Decided by the user. Values the platform hands an app (requests, KV values, SQL rows, queue messages and cache replies, as `lib:json` handles) need no grant. Only `require` is gated: building documents with `require("lib:json")` still needs that module granted, and so does every other module.

## Rationale

The platform made the value, so reading it gives the app nothing it was not already sent; the gate belongs on what code can load. This settles the former question about "not even HTTP or JSON" against payloads that arrive as `lib:json` handles. The code has not been checked for an app that reads a handle without `lib:json`.

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Store values by key](../stories/021-store-values-by-key.md)
