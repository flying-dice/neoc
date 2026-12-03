---
type: story
importance: "Should have"
---

# Use a fast cache and swap its backend

As an app developer, I want a Valkey-shaped cache, so that I get counters, hashes, sorted sets, locks and rate limits with no extra service.

## Acceptance criteria

- The cache works on Postgres by default and on Valkey when a Valkey URL is configured, with the same results.
- A conformance suite passes against both.
- `GET /api/platform` and MCP `platform_info` report which adapter is active.
- Switching the cache starts it empty: nothing is copied between the two.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (2) 44 recorded steps; the handover records them as passing, and this was not rerun.

## Notes

From the code: the cache is allowed to lose data. Expiry (`ex`, `px`, `expire`, `ttl`) applies to string keys only in this version, a command is in the cache only when every adapter gives it the same result, and Valkey keys are prefixed `nc:<app>:` so apps stay apart. There are 19 commands plus the `lock`, `unlock` and `rate_limit` helpers. A cache cannot be bound by another app ([Keep the cache lossy and its commands identical](../decisions/032-keep-the-cache-lossy-and-its-commands-identical.md)).

Only the cache, the queue and telemetry have other adapters; KV, SQL, secrets and bundles are Postgres only.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Keep the cache lossy and its commands identical](../decisions/032-keep-the-cache-lossy-and-its-commands-identical.md)
