# Lute's definitions need luau-lsp's new solver

**Observation.** Under luau-lsp 1.70.1 with the default (old) solver, a strict script that requires `@lute/fs` through the definitions `neoc types` writes reports two errors that are not in the script: `Unknown type 'setmetatable'` at `lute/time.luau:114` and `:127`. Analysed directly, `lute/crypto.luau` and `lute/luau.luau` also report `read keyword is illegal here`. With `--flag:LuauSolverV2=true` (VS Code: `"luau-lsp.fflags.enableNewSolver": true`) every Lute definition file checks clean. neoc's generated `neoc/*.luau` files check clean under both solvers.

**Conditions.** Lute v1.0.0's `definitions/`, as pinned by `crates/neoc-vm-lute/lute`, with luau-lsp 1.70.1 and `--platform=standard`.

**Consequence.** `neoc init` turns the new solver on in `.vscode/settings.json`, and the guide passes the flag to `luau-lsp analyze`. neoc's own test scripts are checked with it too. Moving them over took changes the old solver never asked for: luau-lsp's built-in `assert` takes only a string message under the new solver, so `globals.d.luau` declares one that takes any message and returns every argument it was given, as the runtime's does; a function passed to `pcall` with its arguments is better wrapped in a closure; a table of functions that return several values needs its type on a local, not a cast; and a callback whose result neoc passes on as it is is `(...any) -> ...any`, since a function returning nothing does not satisfy `-> any`.

**Evidence.** `crates/neoc/tests/init.rs`, `a_luau_project_is_typed_by_the_definitions_init_writes`, which runs luau-lsp on a fresh `neoc init` project with the flag.
