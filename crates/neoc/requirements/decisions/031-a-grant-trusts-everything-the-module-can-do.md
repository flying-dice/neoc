---
type: decision
decided_on: 2026-12-06
---

# A grant trusts everything the module can do, `@lute/process` included

Decided by the product owner, 6 December 2026 ("Document it honestly"), after PR 3's review showed that granting `@lute/process` lets a script run any program (`run`, `system`, including `neoc -A ...`) and read and write the environment. neoc keeps one grant per module: allowing a module trusts the script with everything that module can do, as for `std:process`. Per-capability grants inside a module stay out of scope.

Lute's own `@std/path` loads `@lute/process`, so even a script that only joins paths needs that grant, and with it full trust. The documentation says so plainly instead of offering the grant as a narrow one, and `NEOC_ALLOW=@lute/process` is described as full trust for every process it reaches.

## Rationale

The alternatives (a second grant for `run`, `system` and the environment, or a check when they are called) would invent neoc-only permissions inside a Lute module, which neoc has so far ruled out. Saying what a grant really allows keeps the consent meaningful.

## Related

- Story: [Grant modules with flags](../stories/003-grant-modules-with-flags.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [Deny modules by default, per module](002-deny-modules-by-default.md)
- Decision: [Environment variables configure the allow list, alongside the flags](030-environment-variables-configure-the-allow-list.md)
