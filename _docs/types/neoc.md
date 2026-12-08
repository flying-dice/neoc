# Types in your editor and for your agent

Every runtime API neoc offers has a type definition: each `@neoc/*` module, each `@lute/*` module, and the globals neoc adds to Luau's own. luau-lsp reads them, so an editor, or an agent that runs `luau-lsp analyze`, sees the real signature of every call instead of guessing.

## Get them

The types ship outside the runtime, as the `neoc-types` package at each neoc release's version. A project depends on it the way a Node project depends on `@types/node`: neoc 0.4.0 pairs with neoc-types `types-v0.4.0`. A new project already has the dependency:

```sh
neoc init my-app --kind app      # or --kind luau-lib
cd my-app
lute pkg install                 # fetches neoc-types into Packages/
```

`neoc init` writes `loom.config.luau` with the dependency at its own version, plus a `.luaurc` and a `.vscode/settings.json` that point into the installed package. For an existing project, add the dependency yourself:

```luau
-- loom.config.luau
return {
	package = {
		name = "my-app",
		version = "0.1.0",
		dependencies = {
			neoc_types = {
				name = "neoc-types",
				rev = "types-v0.4.0", -- the neoc you run
				source = "https://github.com/flying-dice/neoc",
				sourceKind = "github",
			},
		},
	},
}
```

`lute pkg install` puts the package in `Packages/neoc-types@types-v0.4.0/`. Each release tags it as `types-v<version>`, a commit holding only the definitions ([decision 040](../../crates/neoc/requirements/decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)):

| File | What it types |
| --- | --- |
| `neoc/<m>.luau` | `require("@neoc/<m>")`, generated from the module's Rust |
| `lute/<m>.luau` | `require("@lute/<m>")`, Lute's own definitions at the pinned release |
| `globals.d.luau` | `_NEOC_ARGS` and `assert` as neoc has it (luau-lsp already knows Luau's other globals) |

When you upgrade neoc, change `rev` and the two paths below to the new version, then run `lute pkg install` again.

## Point luau-lsp at them

`.luaurc`:

```json
{
	"languageMode": "strict",
	"aliases": {
		"neoc": "./Packages/neoc-types@types-v0.4.0/neoc",
		"lute": "./Packages/neoc-types@types-v0.4.0/lute"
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
	"luau-lsp.types.definitionFiles": { "neoc": "Packages/neoc-types@types-v0.4.0/globals.d.luau" }
}
```

- `platform.type` is `standard`, because luau-lsp assumes Roblox otherwise.
- The new solver is on because Lute's definitions use its syntax. Under the old solver, a script that requires `@lute/fs` reports errors inside `lute/time.luau` ([journal](log/2026-12-08-lutes-definitions-need-the-new-solver.md)).

An agent or a CI step, from the project folder:

```sh
luau-lsp analyze --platform=standard --flag:LuauSolverV2=true \
  --definitions:@neoc=Packages/neoc-types@types-v0.4.0/globals.d.luau main.luau
```

## Read a module's types

Each module file exports its types under short names, so you annotate with the module you required:

```luau
--!strict
local fs = require("@neoc/fs")
local meta: fs.Metadata? = nil
```

A handle such as a `@neoc/json` array or a `@neoc/fs` watcher is typed as a table with methods. `typeof(value) == "neoc_json_Array"` still works at run time, but the checker does not narrow on it, and the new solver warns that it does not know the name, so compare through a `string` and cast once you have checked:

```luau
local json = require("@neoc/json")
local o = json.object()
o:set("list", json.array())
local kind: string = typeof(o:get("list"))
assert(kind == "neoc_json_Array")
local list = o:get("list") :: json.Array
```

A property you can read but not set, such as a parsed `@neoc/url` URL's `scheme`, is `read`: assigning it is a type error, as it is an error at run time.

A function you hand to the runtime whose result it passes on as it is, such as a `@neoc/task` body, may return nothing, one value or several (`(...any) -> ...any`).

Data whose shape is only known at run time, such as a value a worker sends or a decoded JSON value, is `unknown`, never `any`: check its type (`if type(v) == "string" then`) or cast it once you know (`v :: string`) before you use it ([journal](log/2026-12-08-runtime-data-is-unknown.md)).

A `@lute/vm` child's exports are `unknown` as well: say what you call on it where you create it (`local child = vm.create("./child") :: { add: (number, number) -> (number, number, number) }`; a call answers with its arguments, then the function's results).

A native library (a Rust module you `require` by name) or a NeoCloud module brings no definitions that luau-lsp can find. luau-lsp reports `Unknown require` on that line, and in strict mode the rest of the script stays checked only if you give the module its type where you require it:

```luau
type FastHash = { xxh3: (data: string | buffer, seed: number?) -> string }
local fast_hash = require("fast_hash") :: FastHash
```

`globals.d.luau` also declares the globals Luau has at run time and luau-lsp's standard platform leaves out: `_NEOC_ARGS`, `collectgarbage` and `package`.

## Not covered yet

- `@std/*` and `@batteries/*` are Luau source. luau-lsp reads them where you have Lute's library, but neoc does not write them.
- Native modules you `require` by alias get their own definitions with the module ([story 032](../../crates/neoc/requirements/stories/032-every-runtime-api-is-typed.md), and NEOC-737 for native modules).
