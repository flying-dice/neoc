# `luau.load` reads a non-table environment as a table

- **What:** `luau.load(compiled, chunkname, env)` of Lute v1.0.0 hands `env` to Luau's `luau_load`, which takes it as a table without checking its type. A number, a string or a boolean there is read as a table pointer: the call itself returns a function, and calling it ends the process (exit status 138 on macOS, a bus error).
- **See it:** `scripts/lute.sh run main.luau` (the pinned native binary, macOS) with
  `local luau = require("@lute/luau"); local f = luau.load(luau.compile("return 1"), "=c", 42); print("loaded"); print(f())`
  prints nothing and exits 138.
- **neoc:** refuses it first, catchably: `invalid argument #3 to 'load' (table expected, got number)` (`luaL_checktype`, as `load` does for its other arguments). A table or `nil` loads as in Lute. The refusal is marked `neoc:` in the crate's C++; the feature "Run compiled code" holds it, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) lists it among the known differences.
- **Found:** local PR 6 review (step 12), 2026-12-07.
