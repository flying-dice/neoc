---
type: decision
decided_on: 2026-12-06
---

# Lute is neoc's reference for compatibility and performance

Decided by the product owner, 6 December 2026. Lute, pinned at one release, is the reference neoc is graded against, for behaviour and for speed:

- **Compatibility:** Lute's own tests (`tests/std`, `tests/lute`, `tests/batteries`) at the pinned release, run against neoc as a black box. A test file that needs an API neoc has deliberately deferred is listed with the API it needs; every other file must pass.
- **Performance:** paired workloads run on Lute and on neoc on the same runner. neoc fails above 1.5x Lute's time and warns above 1.1x, the gate the module kit already uses.

OpenResty stays the performance reference for NeoCloud only. This supersedes [Grade performance against the pinned OpenResty reference](024-grade-performance-against-the-openresty-reference.md) for neoc.

## Rationale

A reference should be what the user would otherwise choose. Someone choosing neoc for Luau scripts would otherwise run Lute, not OpenResty; someone choosing NeoCloud would otherwise put Lua behind OpenResty. Running Lute's tests rather than writing our own copies keeps one source of truth for what Lute does.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [Grade performance against the pinned OpenResty reference (NeoCloud)](../../../neocloud/requirements/decisions/039-grade-performance-against-the-openresty-reference.md)
