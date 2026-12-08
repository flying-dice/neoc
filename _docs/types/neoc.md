# Types in your editor and for your agent

Every runtime API neoc offers has a type definition: each `@neoc/*` module, each `@lute/*` module, and the globals neoc adds to Luau's own. luau-lsp reads them, so an editor, or an agent that runs `luau-lsp analyze`, sees the real signature of every call instead of guessing.

## Get them

A new project already has them:

```sh
neoc init my-app --kind app      # or --kind luau-lib
```

That writes the definitions into `my-app/.neoc/types/`, plus a `.luaurc` and a `.vscode/settings.json` that point at them. For an existing project, or after you upgrade neoc, write them again:

```sh
neoc types            # into ./.neoc/types/, replacing what is there
neoc types path/to/project
```

The folder holds the set this neoc was built with. `VERSION` names the neoc that wrote it.

| File | What it types |
| --- | --- |
| `neoc/<m>.luau` | `require("@neoc/<m>")`, generated from the module's Rust |
| `lute/<m>.luau` | `require("@lute/<m>")`, Lute's own definitions at the pinned release |
| `globals.d.luau` | `_NEOC_ARGS` (luau-lsp already knows Luau's own globals) |

## Point luau-lsp at them

`.luaurc`:

```json
{
	"languageMode": "strict",
	"aliases": {
		"neoc": "./.neoc/types/neoc",
		"lute": "./.neoc/types/lute"
	}
}
```

neoc itself ignores these two aliases. It always mounts its own `@neoc` and `@lute`, so they only steer the editor.

VS Code (`.vscode/settings.json`, which `neoc init` writes):

```json
{
	"luau-lsp.platform.type": "standard",
	"luau-lsp.sourcemap.enabled": false,
	"luau-lsp.fflags.enableNewSolver": true,
	"luau-lsp.types.definitionFiles": { "neoc": ".neoc/types/globals.d.luau" }
}
```

- `platform.type` is `standard`, because luau-lsp assumes Roblox otherwise.
- The new solver is on because Lute's definitions use its syntax. Under the old solver, a script that requires `@lute/fs` reports errors inside `lute/time.luau` ([journal](log/2026-12-08-lutes-definitions-need-the-new-solver.md)).

An agent or a CI step, from the project folder:

```sh
luau-lsp analyze --platform=standard --flag:LuauSolverV2=true \
  --definitions:@neoc=.neoc/types/globals.d.luau main.luau
```

## Read a module's types

Each module file exports its types under short names, so you annotate with the module you required:

```luau
--!strict
local fs = require("@neoc/fs")
local meta: fs.Metadata? = nil
```

A handle such as a `@neoc/json` array or a `@neoc/fs` watcher is typed as a table with methods. `typeof(value) == "neoc_json_Array"` still works at run time, but the checker does not narrow on it, so cast once you have checked:

```luau
local json = require("@neoc/json")
local o = json.object()
o:set("list", json.array())
assert(typeof(o:get("list")) == "neoc_json_Array")
local list = o:get("list") :: json.Array
```

Data whose shape is only known at run time, such as a value a worker sends, is `any`. Check it before you use it.

## Not covered yet

- `@std/*` and `@batteries/*` are Luau source. luau-lsp reads them where you have Lute's library, but neoc does not write them.
- Native modules you `require` by alias get their own definitions with the module ([story 032](../../crates/neoc/requirements/stories/032-every-runtime-api-is-typed.md), and NEOC-737 for native modules).
