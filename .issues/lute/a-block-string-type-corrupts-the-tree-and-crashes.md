# A `[[...]]` string type corrupts the syntax tree and then crashes Lute

- **What:** Lute v1.0.0's `luau.parse` pushes nothing for a block-string singleton type (`type T = [[x]]`, `[==[x]==]`, or a table type's key `{ [ [[k]] ]: number }`), so the walk of the tree loses its place on the Lua stack. The tree it returns is wrong (the first statement of `type T = [==[x]==]` has no `tag`, and its `type` is the alias statement itself), and repeated, the unbalanced stack ends the process with a segmentation fault.
- **See it:** `scripts/lute.sh run main.luau` (the pinned native binary, macOS) with
  `local alias = require("@lute/luau").parse("type T = [==[x]==]").root.statements[1]; print(alias.tag, alias.type and alias.type.tag)`
  prints `nil	typealias`. Parsing 300 lines of `type T<i> = [[x]] | { [ [[y]] ]: number }` in one call ends Lute with a segmentation fault.
- **neoc:** parses these as a string type with `quoteStyle = "block"` and the right `blockDepth` and `token`, and a multi-line block string ends on the line where it ends. The fix is marked `neoc:` in the crate's C++ (`crates/neoc-vm-lute-native/luau/cpp/luau.cpp`); the feature "Read a source as a syntax tree" and `src/lib_tests.rs` hold it; [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) lists it among the known differences.
- **Found:** local PR 6 review (step 12), and again by the per-crate features round for `@lute/luau`, 2026-12-07.
