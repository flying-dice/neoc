---
type: decision
decided_on: 2026-12-06
---

# No Luau type checker for now: `luau.typeofModule` stays absent

Decided by the product owner, 6 December 2026 ("Not now: 25/26"). Lute's `luau.typeofModule` needs Luau's type checker (the Analysis library), which the Luau that mlua bundles does not ship. Adding it means vendoring about 100,000 lines of Luau's C++ and porting Lute's `type.cpp`, at a cost of minutes on a clean build and megabytes on the binary. neoc leaves `typeofModule` absent and accepts the cost: the three `LuauTypeofModuleSuite` cases of Lute's `tests/std/luau.test.luau` fail, so story 030's goal is 25 of Lute's 26 test files, with that file passing every other case.

Revisit when neoc's own toolchain needs a type checker (`check`, lint), which would also close this gap.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Decision: [Lute is neoc's reference for compatibility and performance](026-lute-is-neocs-reference.md)
