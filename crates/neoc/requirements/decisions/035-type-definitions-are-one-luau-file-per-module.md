---
type: decision
decided_on: 2026-12-06
---

# Type definitions are one `.luau` file per module

Decided by the product owner, 6 December 2026. Generated type definitions (what mlua-ir emits and luau-lsp reads) are one Lute-style `<module>.luau` definition file per module, reached by the same alias `require` uses, so luau-lsp types `require("@neoc/fs")` directly. This replaces the single `declare` file with an overloaded `require("std:fs")`. The TypeScript declarations generator stays, but `.d.ts` output is not one of a module's gates.

Built by [story 032](../stories/032-every-runtime-api-is-typed.md): the generator is the `neoc-types` crate (`tooling/neoc-types`), in neoc rather than in mlua-ir for now, and the set is committed at `tooling/neoc-types/types/`.

## Related

- Decision: [Native modules are required through Luau aliases](033-native-modules-are-required-through-luau-aliases.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
