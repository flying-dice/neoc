---
type: story
importance: "Must have"
---

# Require my own Luau files

> **Changing 2026-12-06:** requiring my own files moves to Luau's require-by-string rules ([decision 027](../decisions/027-resolve-modules-by-luau-require-by-string.md)); the criteria below describe what ships today, and its performance criterion moves to Lute as the reference ([decision 026](../decisions/026-lute-is-neocs-reference.md)).

As a product engineer, I want `require("name")` to load my own Luau files, so that I can split a program into files and libraries without learning a new module system.

## Acceptance criteria

- With the default `package.path`, `require("greet")` loads `./greet.luau`, then `./greet.lua`, `./greet/init.luau`, `./greet/init.lua`, in that order.
- `./` is the working directory (for a script run from a path), not the script's folder; a file requires its neighbours by name from that root.
- `require("a.b")` loads `a/b.luau`: the dot is the directory separator.
- A file runs once; a second `require` returns the same value from `package.loaded`.
- A module that returns nothing is stored in `package.loaded` as `true`.
- A require cycle is an error that contains `loop or previous error loading module`.
- A name that contains `/`, `\` or `:` is never looked up as a file or library; `require("a/b")` says `'a/b' is a path, not a module name: use dots for folders`. A name that starts with `./`, `../` or `@` is a path, resolved by Luau's require-by-string ([story 031](031-use-lutes-json-library-unchanged.md)).
- A local Luau file loads with no prompt and no entry in `allow`; what it requires itself is still checked against the allowed modules.
- When no loader finds a module, the error lists each place tried (the preload entry, each `package.path` file), and says how to require a native library through an alias.
- A module with a syntax or run-time fault names the module and its file, and a failed module is not remembered as loaded.
- Requiring my own file responds within 1.5x of the pinned OpenResty reference for the same program; above 1.1x it warns. ([decision](../decisions/024-grade-performance-against-the-openresty-reference.md))

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9, 10; 11 is measured by the paired `cli-require` reference lane as the neoc/OpenResty ratio through `ratio_gate` (fail above 1.5x, warn above 1.1x; see the [decision](../decisions/024-grade-performance-against-the-openresty-reference.md)), which moves into the features with the module kit's builtin mode.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Decision: [Follow Lua 5.1 module loading exactly](../decisions/006-follow-lua-51-module-loading-exactly.md)
