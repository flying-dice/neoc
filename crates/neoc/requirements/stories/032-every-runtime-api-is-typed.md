---
type: story
importance: "Must have"
jira: NEOC-743
---

# Every runtime API is typed in my editor

As a script author or a coding agent, I want every runtime API typed, so that my editor and my agent never have to guess a function's shape.

## Acceptance criteria

- Every runtime module has a type definition file, one Luau file per module, reached by the alias `require` uses ([decision 035](../decisions/035-type-definitions-are-one-luau-file-per-module.md)): `neoc/<m>.luau` for each `@neoc/<m>` of `neoc-vm-std` and the `neoc-vm-lib-*` crates, `lute/<m>.luau` for each `@lute/<m>`, and `globals.d.luau` for the globals neoc adds to Luau's own (`_NEOC_ARGS`). With a `.luaurc` that aliases `neoc` and `lute` to those folders, luau-lsp types `require("@neoc/fs")` and `require("@lute/fs")` with nothing else to set up.
- The `@neoc/*` definitions are generated from the modules' Rust through the mlua-ir schema, and the `@lute/*` ones are Lute's own `definitions/` from the pinned release, unchanged except that `any` in what a function returns is written `unknown`, as for `@neoc/*`. The generated set is committed at `tooling/neoc-types/types/`, and a test fails, naming the command that regenerates it, when it differs from what the source generates.
- A project gets them without hunting: they ship with each release outside the runtime, as the `neoc-types` package a project adds as a Lute dependency at the runtime's version and installs with `lute pkg install`, as a Node project installs `@types/node` ([decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)); `neoc init` writes that dependency for an `app` and a `luau-lib`, with the `.luaurc` and `.vscode/settings.json` that point at the installed package ([story 012](012-start-a-project.md), criterion 10); and [the guide](../../../../_docs/types/neoc.md) says how an editor or an agent picks them up.
- A check proves the coverage: the example scripts and the scripts in the `.feature` files type-check under luau-lsp in strict mode, and no runtime call's result is typed `any`. A scenario that misuses an API on purpose, to show how the runtime refuses it, is tagged `@untyped` with a `# untyped:` line that says why, and is left out.

**Status today:** met 1, 2, 3 and 4. What is checked, in CI with luau-lsp installed and its new solver on (the settings `neoc init` writes):

- every script in every runtime crate's and the CLI's `features/*.feature` type-checks. That covers the background, each scenario and each row of an outline, read the way the feature runner reads them: the `.luau` and `.lua` files a scenario writes (neoc runs a `.lua` file as Luau) (including generated ones and Lute's compatibility examples), the files it puts in a zip archive, and the inline snippets neoc runs with `-e` or `--eval`. A step that carries text the check does not know fails it. Each in strict mode against the generated definitions, with the `neoc` and `lute` aliases and any `.luaurc` the scenario writes. A script that turns the check off (`--!nocheck`, `--!nonstrict`) fails it. The check prints how many scenario runs it checked and how many it left out (`tooling/neoc-types/tests/strict_luau.rs`). The check fails if luau-lsp crashes, is killed, cannot read a file or a definitions file, or does not report the one error in a sentinel script it checks alongside the rest, so a run that checked nothing cannot pass. A checked script whose code uses `any` fails it too, since any call on an `any` goes unchecked. That includes the expressions interpolated into a backtick string, but not comments or the text of strings. A scenario that hands a call a wrong value on purpose is `@untyped`;
- every script of every example project under `examples/` type-checks in strict mode. A Luau library the example's README loads through `package.path` (`LUA_PATH="../text_utils/?.luau;;"`) is put beside the scripts, where the runtime would also find it. A module luau-lsp cannot find at all (a native library, a NeoCloud module) has its type given where it is required (`require("fast_hash") :: FastHash`). The check allows luau-lsp's "Unknown require" only on such a line, so no call on what the require returns goes unchecked;
- no runtime call's result is `any` in the definitions, `@neoc/*` and `@lute/*` alike: data whose shape is decided at run time (an mlua-ir `Unknown`, a `@lute/vm` child's exports, the function `luau.load` returns) is `unknown`, which a script must check or cast before it uses (`no_runtime_call_returns_any`, [journal](../../../../_docs/types/log/2026-12-08-runtime-data-is-unknown.md)). This is a breaking change for a strict script that used such a result as a definite type;
- the runtime's own typed scripts (`crates/neoc-vm/tests/scripts/*.luau` and the CLI's `tests/fixtures/syntax.luau`) and a project `neoc init` writes type-check in strict mode with no type error;
- the pinned Lute's `lute pkg install` installs the dependency `neoc init` writes from a stand-in for GitHub that serves only the archive of the revision it pins, and luau-lsp then checks the project with its own settings. A release does the same against GitHub with its own `types-v` tag before it publishes a binary. This has not run yet; the first release with it is the next one;
- scripts that misuse an API are refused, so a definition that goes loose fails the check. The misuses covered are writing a read-only property, taking a result as the wrong type, a wrong argument, a missing function, a fallible result taken as certain, and a `@lute/*` result taken as the wrong type.

Limits of what is met:

- A userdata (a `@neoc/json` array, a `@neoc/fs` watcher) is a table type with `self` methods, because a Luau module cannot declare an extern type. `typeof(value) == "neoc_json_Array"` still tells them apart at run time, but the checker does not narrow on it: a script casts after checking (`value :: json.Array`).
- A property with a getter and no setter is `read`, so writing it is a type error.
- Lute's own definitions use the new solver's syntax (`read` fields, the `setmetatable` type function), so the checks and a project's settings use luau-lsp's new solver.
- `@std/*` and `@batteries/*` are Luau source; they are not in the set.
- A native library and a NeoCloud module bring no definitions that luau-lsp can find, so a strict script states their types itself where it requires them. Definitions shipped with a native module are NEOC-737.
- A `@lute/vm` child's exports are `unknown` until the script states their type (`vm.create("./child") :: { add: (number, number) -> (number, number, number) }`).
- A callback the script hands the runtime gets its arguments as `...any` (a `@neoc/task` body's arguments, for one). These are values the script handed over itself, but the checker does not follow them through.
- A scenario tagged `@untyped` is not checked. These scenarios are the deliberate misuses, each in a scenario of its own so that the valid calls beside it stay checked, plus Lute's unchanged test projects (feature 030, 031), a native library (010), and two that read a syntax-tree node Lute's definitions do not describe.
- `globals.d.luau` also declares `collectgarbage` and `package`, which Luau has at run time and luau-lsp's standard platform leaves out.

## Notes

How a project gets the set is [decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md) (Jira NEOC-749, decided by the product owner). The package is the `types-vX.Y.Z` tag each release adds, on a commit that holds only `tooling/neoc-types/types/`. The runtime mounts `@neoc` and `@lute` whatever a project's `.luaurc` says, so the aliases reach only the editor.

## Related

- Decision: [Type definitions are one `.luau` file per module](../decisions/035-type-definitions-are-one-luau-file-per-module.md)
- Decision: [Type definitions ship as a package a project installs](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)
- Decision: [No Luau type checker for now](../decisions/032-no-luau-type-checker-for-now.md) (unaffected: luau-lsp checks outside the runtime)
- Story: [Start a project of the right kind](012-start-a-project.md)
