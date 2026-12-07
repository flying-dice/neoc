---
type: decision
decided_on: 2026-12-07
---

# `collectgarbage` is offered beyond Lute, with Luau's own options

Decided by the user, 7 December 2026, while doing NEOC-725. The ticket said Lute v1.0.0 provides `collectgarbage`. It does not. The pinned release binary (`scripts/lute.sh`, digest-checked) answers `type(collectgarbage)` with `nil`, and `collectgarbage()` fails with `attempt to call a nil value`. Lute's `setupState` (`lute/runtime/src/runtime.cpp`) opens Luau's libraries and nothing more, and Luau's base library (`VM/src/lbaselib.cpp`) has no `collectgarbage`. Only Luau's own command line adds one (`CLI/src/Repl.cpp` at the Luau revision Lute pins, `4ca11dbc`). Given that evidence, the user chose to offer it anyway, as a deliberate difference from Lute.

## What neoc offers

- **`neoc run`, its `@neoc/thread` workers and the engine an executable or package runs** (`package::make_engine`) offer `collectgarbage` with the options of Luau's command line, the only `collectgarbage` Luau has:
  - `collectgarbage()` and `collectgarbage("collect")` run a full collection and return nothing.
  - `collectgarbage("count")` returns the heap's size in whole KiB, a number (`lua_gc(L, LUA_GCCOUNT, 0)`, as `gcinfo()` gives it).
  - Any other option raises `collectgarbage must be called with 'count' or 'collect'` after the caller's position. An argument that is not a string or a number raises `invalid argument #1 to 'collectgarbage' (string expected, got <type>)`. A number is read as its string form, as `luaL_optstring` reads it. Arguments after the first are ignored.
  - Lua 5.1's other options (`stop`, `restart`, `step`, `setpause`, `setstepmul`, `isrunning`) are not offered. Luau has none of them.
- **An engine an embedder builds from `make_bare_engine`** (a NeoCloud app, its workers) offers `collectgarbage("count")` only. A collection there (`collectgarbage()` or `"collect"`) raises `collectgarbage must be called with 'count'`. This is the rule Luau's sandbox and mlua's sandbox mode follow. A full collection cannot be interrupted by the app's time budget, and an app shares its node with other apps. The count only says what `gcinfo()` already says.
- A worker never gets more than its parent ([decision 016](016-workers-never-get-more-than-their-parent.md)): a worker of a count-only engine is count-only too.
- The built-in is read-only like every other built-in in `neoc run`. A script's own global named `collectgarbage` shadows it for that script, as any other global does.

## Rationale

A script ported from Luau's command line, or written for Lua, reaches for `collectgarbage("count")` to watch its memory, and `collectgarbage()` to settle the heap before measuring it, as neoc's own tests do. Offering it costs a Lute script nothing. A script written for Lute never calls it, because it would fail on Lute, so every Lute script runs on neoc as it did before. The cost is the other way round: a script that calls `collectgarbage` runs on neoc and fails on Lute v1.0.0. Script authors who want both runtimes guard the call (`if collectgarbage then ... end`), which the guide says.

The options are Luau's, not Lua 5.1's or mlua's. Lute is built on Luau, and Luau's own command line is the only `collectgarbage` in its world. mlua's `stop`, `restart`, `step` and `isrunning` would let a script switch off the collector that keeps neoc's handles and memory limits honest.

## How it is checked

- `crates/neoc-vm-core/features/collect-garbage.feature` holds the `@neoc-only` scenarios for each option and each error. One `@needs-lute` scenario runs the same script on the pinned Lute and pins its answer, `nil`. If a later pin of Lute gains `collectgarbage`, that scenario fails, and this decision is revisited so that neoc follows Lute's options.
- `crates/neocloud/features/033-keep-an-app-within-limits.feature` (criterion 8 of NeoCloud's story 033) deploys an app to a running node and checks that `"count"` answers and a collection is refused there. A NeoCloud app starts no workers: `@neoc/thread` is not in NeoCloud's offered catalogue.
- The engine's unit tests check the count-only engine and its workers, and check that a collection frees what nothing refers to (a weak table's value is cleared). Workers of a count-only engine are checked only there, at the engine: no product starts one today. The feature checks a `neoc run` worker, which collects.
- `spec/neoc/test_025_workers_inherit_permissions.py` checks that a worker of `neoc run` sees the same globals as its parent, `collectgarbage` among them.

## Related

- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md) (known difference)
- Story: [Run with only allowed modules](../stories/001-run-with-only-allowed-modules.md) (the globals a script starts with)
- Design: [Built-in module catalogue](../designs/006-built-in-module-catalogue.md)
- Decision: [Be a drop-in replacement for Lute](025-be-a-drop-in-replacement-for-lute.md)
- Decision: [Lute is neoc's reference](026-lute-is-neocs-reference.md)
- Decision: [A worker is never offered more than its parent](016-workers-never-get-more-than-their-parent.md)
