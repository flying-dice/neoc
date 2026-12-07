# The syntax tree names `local` for a `const` declaration

- **What:** Lute v1.0.0's `luau.parse` accepts `const x = 1` and `const function f() end`, but the tree's `localKeyword` token says `local` (`text == "local"`), so printing the tree back (`@std/syntax`'s printer) turns the program's `const` into `local`.
- **See it:** `scripts/lute.sh run main.luau` (the pinned native binary, macOS) with
  `local stat = require("@lute/luau").parse("const x = 1").root.statements[1]; print(stat.tag, stat.localKeyword.text)`
  prints `local	local`.
- **neoc:** keeps the keyword as written: `local	const`, and `localfunction	const` for `const function`, so a parse and print round trip leaves `const` as it is. The crate's README and the feature "Read a source as a syntax tree" say so, and [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) lists it among the known differences.
- **Found:** local PR 6 review (step 12), and again by the per-crate features round for `@lute/luau`, 2026-12-07.
