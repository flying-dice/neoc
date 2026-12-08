---
type: decision
decided_on: 2026-12-08
jira: NEOC-749
---

# Type definitions are written into the project, not into the home folder

Decided provisionally by the story's owner, 8 December 2026, on the conservative path so that NEOC-743 is not blocked; the product owner confirms or reverses it in Jira NEOC-749.

**Question.** Where do the per-module type definitions ([decision 035](035-type-definitions-are-one-luau-file-per-module.md)) live, so that luau-lsp finds `require("@neoc/fs")` through `.luaurc`?

**Options.** Lute's `lute setup` writes its definitions into `~/.lute/typedefs/<version>/` and a `.luaurc` pointing there with `~/` (luau-lsp expands it). That would be a third folder neoc writes outside the project, beside the native cache and the trust store that [story 027](../stories/027-know-where-neoc-keeps-its-files.md) lists. The other way is to write them into the project.

**Outcome.** Into the project: `neoc types [DIR]` writes the set this neoc carries into `DIR/.neoc/types/` (`neoc/`, `lute/`, `globals.d.luau`, `VERSION`), replacing that folder whole, and `neoc init` does the same for an `app` and a `luau-lib`. The `.luaurc` aliases are relative (`./.neoc/types/neoc`), so a project reads the same on every machine.

**Rationale.** It adds nothing outside the project, so story 027's promise holds; the set always matches the neoc that wrote it; and moving to the home folder later changes only where `neoc types` writes and the paths `neoc init` puts in `.luaurc`.

## Related

- Story: [Every runtime API is typed in my editor](../stories/032-every-runtime-api-is-typed.md)
- Story: [Know where neoc keeps what is mine](../stories/027-know-where-neoc-keeps-its-files.md)
