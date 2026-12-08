# Data the runtime decides at run time is `unknown`, not `any`

**Observation.** Checking every script in neoc's `.feature` files in strict mode against the definitions found runtime results typed `any` (a decoded JSON value, a value a worker sends, a `@lute/*` result Lute declares as `any`). luau-lsp accepts any use of an `any`, so those calls proved nothing. The definitions now give such results the type `unknown`, which a script must check or cast before it uses. A test fails when a runtime call's result is `any` again. The check also found two globals luau-lsp's standard platform does not declare but Luau's runtime has, `collectgarbage` and `package`, which `globals.d.luau` now declares.

**Conditions.** neoc's definitions as generated at `tooling/neoc-types/types/`, luau-lsp 1.70.1 with the new solver. Lute's own `definitions/` are unchanged except that a result they declare as `any` is written as `unknown`. Parameters of callbacks you hand the runtime stay `...any`, since a function with any arguments must fit.

**Consequence.** Breaking for a strict script that used such a result as a definite type. Narrow it first (`if type(v) == "string" then`), or cast it once you know its type (`v :: string`). A scenario that misuses an API on purpose, to show how the runtime refuses it, is tagged `@untyped` with a `# untyped:` line that says why. Every other scenario must type-check.

**Evidence.** `tooling/neoc-types/tests/strict_luau.rs`, `every_feature_script_type_checks_in_strict_mode`, and `tooling/neoc-types/src/lib.rs`, `no_runtime_call_returns_any`.
