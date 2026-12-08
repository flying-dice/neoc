---
type: decision
decided_on: 2026-12-08
jira: NEOC-749
---

# Type definitions ship as a package a project installs

Decided by the product owner, 8 December 2026 (Jira NEOC-749). It replaces the provisional choice that `neoc types` and `neoc init` write the definitions into a project's `.neoc/types/`.

**Question.** How does a project get the per-module type definitions ([decision 035](035-type-definitions-are-one-luau-file-per-module.md)), so that luau-lsp finds `require("@neoc/fs")` through `.luaurc`?

**Options.** neoc could write them itself, into the home folder (as `lute setup` writes `~/.lute/typedefs/<version>/`) or into the project (`neoc types`, writing `.neoc/types/`). Or they could ship outside the runtime, as a package the project depends on, the way a Node project installs `@types/node` at the version of the Node it runs.

**Outcome.** A package, outside the runtime. The type definitions are the `neoc-types` package, versioned with neoc: runtime 3.10 pairs with types 3.10, and nothing more. A project adds it as a Lute dependency in `loom.config.luau` and installs it with `lute pkg install`. The package's source is this repository at the release's tag; its `crates/neoc-vm/types/` holds the set (`neoc/`, `lute/`, `globals.d.luau`). `neoc init` writes the dependency at its own version (its release tag; a development build pins the commit it was built from), and the `.luaurc` aliases and `.vscode/settings.json` that point into `Packages/neoc-types@<rev>/crates/neoc-vm/types/`. neoc has no `types` command and writes no definitions itself.

**Rationale.** It is the model people know from Node: the types are a dependency, pinned beside the runtime's version, installed by the package manager the project already uses. neoc writes nothing outside the project ([story 027](../stories/027-know-where-neoc-keeps-its-files.md)) and has no file-replacement code to harden. A release publishes the package by being tagged, with no new repository or registry. The cost is that `lute pkg install` downloads the repository's archive at that tag, not the type files alone, and that the alias paths name the version, so an upgrade changes the `rev` and the two paths together.

## Related

- Story: [Every runtime API is typed in my editor](../stories/032-every-runtime-api-is-typed.md)
- Story: [Start a project of the right kind](../stories/012-start-a-project.md)
- Decision: [Type definitions are one `.luau` file per module](035-type-definitions-are-one-luau-file-per-module.md)
