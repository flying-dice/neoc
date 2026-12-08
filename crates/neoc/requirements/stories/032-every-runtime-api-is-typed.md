---
type: story
importance: "Must have"
jira: NEOC-743
---

# Every runtime API is typed in my editor

As a script author or a coding agent, I want every runtime API typed, so that my editor and my agent never have to guess a function's shape.

## Acceptance criteria

- Every runtime module has a type definition file, one Luau file per module, reached by the alias `require` uses ([decision 035](../decisions/035-type-definitions-are-one-luau-file-per-module.md)): `neoc/<m>.luau` for each `@neoc/<m>` of `neoc-vm-std` and the `neoc-vm-lib-*` crates, `lute/<m>.luau` for each `@lute/<m>`, and `globals.d.luau` for the globals neoc adds to Luau's own (`_NEOC_ARGS`). With a `.luaurc` that aliases `neoc` and `lute` to those folders, luau-lsp types `require("@neoc/fs")` and `require("@lute/fs")` with nothing else to set up.
- The `@neoc/*` definitions are generated from the modules' Rust through the mlua-ir schema, and the `@lute/*` ones are Lute's own `definitions/` from the pinned release, unchanged. The generated set is committed at `crates/neoc-vm/types/`, and a test fails, naming the command that regenerates it, when it differs from what the source generates.
- A project gets them without hunting: they ship with each release outside the runtime, as the `neoc-types` package a project adds as a Lute dependency at the runtime's version and installs with `lute pkg install`, as a Node project installs `@types/node` ([decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)); `neoc init` writes that dependency for an `app` and a `luau-lib`, with the `.luaurc` and `.vscode/settings.json` that point at the installed package ([story 012](012-start-a-project.md), criterion 10); and [the guide](../../../../_docs/types/neoc.md) says how an editor or an agent picks them up.
- A check proves the coverage: the example scripts and feature scripts type-check under luau-lsp in strict mode with no unknown or `any`-typed runtime calls.

**Status today:** met 1, 2 and 3. Criterion 4 is not met. What is checked today, in CI with luau-lsp installed and its new solver on (the settings `neoc init` writes):

- the runtime's own typed scripts (`crates/neoc-vm/tests/scripts/*.luau` and the CLI's `tests/fixtures/syntax.luau`) and a project `neoc init` writes type-check in strict mode with no type error;
- in CI the package is put where `lute pkg install` puts it from the checkout; a real `lute pkg install` (pinned Lute) of the dependency `neoc init` writes was run by hand against a pushed commit and put the set where `.luaurc` points (it needs the network, so CI does not run it). Until a release tag carries the set, only development builds' dependencies (a commit) resolve;
- scripts that misuse an API (writing a read-only property, taking a result as the wrong type, a wrong argument, a missing function, a fallible result taken as certain, a `@lute/*` result taken as the wrong type) are refused, so a definition that goes loose fails the check.

What is missing for criterion 4:

- The example scripts under `examples/` and the scripts embedded in the `.feature` files are not type-checked: the examples load their libraries through `package.path`, which luau-lsp does not follow, and the feature scripts are docstrings, not files.
- Nothing proves a script makes no `any`-typed runtime call. Data whose shape is decided at run time (an mlua-ir `Unknown`, such as a decoded JSON value) is `any`, the only way Luau has to say "check before you use it".

Limits of what is met:

- A userdata (a `@neoc/json` array, a `@neoc/fs` watcher) is a table type with `self` methods, because a Luau module cannot declare an extern type. `typeof(value) == "neoc_json_Array"` still tells them apart at run time, but the checker does not narrow on it: a script casts after checking (`value :: json.Array`).
- A property with a getter and no setter is `read`, so writing it is a type error.
- Lute's own definitions use the new solver's syntax (`read` fields, the `setmetatable` type function), so the checks and a project's settings use luau-lsp's new solver.
- `@std/*` and `@batteries/*` are Luau source; they are not in the set.

## Notes

How a project gets the set is [decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md) (Jira NEOC-749, decided by the product owner). The package is the repository at a release's tag, whose `crates/neoc-vm/types/` holds the set, so a release publishes it with nothing more. The runtime mounts `@neoc` and `@lute` whatever a project's `.luaurc` says, so the aliases reach only the editor.

## Related

- Decision: [Type definitions are one `.luau` file per module](../decisions/035-type-definitions-are-one-luau-file-per-module.md)
- Decision: [Type definitions ship as a package a project installs](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)
- Decision: [No Luau type checker for now](../decisions/032-no-luau-type-checker-for-now.md) (unaffected: luau-lsp checks outside the runtime)
- Story: [Start a project of the right kind](012-start-a-project.md)
