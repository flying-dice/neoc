# 2026-12-07 · `collectgarbage` is offered, beyond Lute

A neoc script now has `collectgarbage`, with the options of Luau's own command line: `collectgarbage()` or `collectgarbage("collect")` runs a full collection and returns nothing, and `collectgarbage("count")` returns the heap's size in whole KiB, the number `gcinfo()` gives. Any other option raises `collectgarbage must be called with 'count' or 'collect'`. This [supersedes the 2026-12-06 entry](2026-12-06-lutes-built-ins-read-only.md) on `collectgarbage`, which listed it as absent.

```sh
neoc run --no-prompt -e 'local before = collectgarbage("count"); collectgarbage(); print(typeof(before), pcall(collectgarbage, "step"))'
# number  false   collectgarbage must be called with 'count' or 'collect'
```

The observation that led here: Lute v1.0.0 has **no** `collectgarbage`. Its release binary answers `type(collectgarbage)` with `nil`, because Lute opens Luau's libraries and Luau's VM has none. Only Luau's command line (`CLI/src/Repl.cpp`) adds one. neoc offers it anyway, by [decision 038](../../../crates/neoc/requirements/decisions/038-collectgarbage-is-offered-beyond-lute.md), so a script can watch its memory and settle the heap before it measures.

When it holds:

- **`neoc run`, its `@neoc/thread` workers, and executables and packages** get both options. The built-in is read-only like the others. A script's own `collectgarbage = ...` shadows it for that script.
- **NeoCloud apps** get `collectgarbage("count")` only. `collectgarbage()` and `"collect"` raise `collectgarbage must be called with 'count'`, because an app's time budget cannot interrupt a full collection. An app's workers are the same.
- **Lua 5.1's other options are not there.** `stop`, `restart`, `step` and the rest are Lua 5.1's, and Luau has none of them.

In practice, every Lute script runs on neoc as before, since one that called `collectgarbage` would fail on Lute. A script that calls it runs on neoc only. For code that must run on both, guard the call: `if collectgarbage then collectgarbage() end`.

Evidence: [`crates/neoc-vm-core/features/collect-garbage.feature`](../../../crates/neoc-vm-core/features/collect-garbage.feature), whose last scenario runs the same script on the pinned Lute and pins its `nil`; the `@ac-3` scenario in [feature 001](../../../crates/neoc/features/001-run-with-only-allowed-modules.feature); and the engine tests `collectgarbage_collects_and_counts` and `a_bare_engine_only_counts_until_collection_is_allowed` in `crates/neoc-vm-core/src/engine.rs`.
