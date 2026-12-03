---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Keep the cache lossy and its commands identical

The cache may lose data. A command is in the cache only when every adapter gives it the same result, which a conformance suite of 44 recorded steps checks. Expiry applies to string keys only in this version. Keys are private to an app and cannot be shared.

## Rationale

Apps can move from Postgres to Valkey without noticing, and the cache never promises durability.

## Related

- Story: [Use a fast cache and swap its backend](../stories/026-use-a-fast-cache-and-swap-its-backend.md)
