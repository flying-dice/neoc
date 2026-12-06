---
type: decision
decided_on: 2026-12-06
---

# External modules move to the new process after `lute` lands, as v0.3.0

Decided by the product owner, 6 December 2026. The work stays on the `lute` branches of neoc, mlua-ir and neoc-module-dev-skill until it is ready; then neoc's `lute` merges into `develop`, v0.3.0 is cut, and the published module kit, neoc-module-dev-skill's pins, neoc-module-template and the `neoc-vnd-*` repositories move to v0.3.0 together, in one coordinated step. Repositories still on the pre-template layout (`neoc-vnd-serde-json`, `neoc-vnd-toml`) are regenerated from the template first.

Also settled with it, from the module authoring analysis: performance is gated against a release build of the pinned Lute wherever Lute or `@std` does the same task, and against OpenResty wherever OpenResty does (fail above 1.5x, warn above 1.1x), with Go reported as an informative reference; `@lute/*` crates stay in plain mlua, with a check of their exports against Lute's `definitions/*.luau`.

## Related

- Decision: [Lute is neoc's reference for compatibility and performance](026-lute-is-neocs-reference.md)
- Decision: [Grade performance against the pinned OpenResty reference](024-grade-performance-against-the-openresty-reference.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
