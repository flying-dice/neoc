---
type: decision
decided_on: 2026-12-06
---

# Grade performance against the pinned OpenResty reference, where a criterion asks

> **Superseded for neoc 2026-12-06** by [Lute is neoc's reference for compatibility and performance](026-lute-is-neocs-reference.md). OpenResty stays NeoCloud's performance reference.

Decided by the product owner, 6 December 2026. Performance is an acceptance criterion relative to the pinned OpenResty reference: fail above 1.5x, warn above 1.1x (the module kit's `max_ratio` and `warn_ratio`). The gate applies only to paired workloads that a story's criterion names, derived from `features.json`; all other paired workloads, including every built-in module, are reported until their criteria exist. Per-test pytest wall-time probes are retired. The full decision, with the known failing KV criterion, is in the NeoCloud vault.

## Related

- Decision: [Grade performance against the pinned OpenResty reference](../../../neocloud/requirements/decisions/039-grade-performance-against-the-openresty-reference.md)
- Benchmark: [neoc against OpenResty](../../benchmarks/openresty/README.md)
