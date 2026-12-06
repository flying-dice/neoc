---
type: decision
decided_on: 2026-12-06
---

# Grade performance against the pinned OpenResty reference, where a criterion asks

Decided by the product owner, 6 December 2026. Performance is an acceptance criterion relative to the pinned OpenResty reference: within 1.5x of the reference fails above that and warns above 1.1x (the module kit's `max_ratio` and `warn_ratio`). The gate applies only to paired workloads that a story's criterion names, derived from `features.json` (the `paired-reference-lane` entries and the comparisons that list their criterion); every other paired workload is reported (labelled, with a warning above 1.1x) until its criteria exist. Per-test pytest wall-time probes are retired.

## Rationale

Stories stay generic, and speed is stated once, against something users can compare with. A budget per test measured how long a test took, not how the product compares with what it replaces. Internal-module performance stays report-only until each module's rollout adds its criteria, so the gate never fails on a workload no story asks about. The bounds are constants in one place (`ratio_gate.py`), a comparison may only tighten them, and the paired lanes read the gated set from the inventory, so nothing is listed twice.

## Known failing criterion

Story 021's criterion 5 (a scalar put and get within 1.5x) is not met today: the accepted `platform-kv` reference shows 1.61x on get and 1.40x on put. It is an honest failing criterion, to be fixed by the performance work, not relaxed.

## Related

- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Benchmark: [Feature benchmark, performance criteria](../../benchmarks/features/README.md)
- Decision: [Share one implementation with neoc](021-share-one-implementation-with-neoc.md)
