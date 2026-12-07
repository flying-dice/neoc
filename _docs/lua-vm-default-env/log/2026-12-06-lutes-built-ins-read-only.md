# 2026-12-06 · A script starts with Lute's built-ins, read-only

A neoc script now starts with the globals and libraries Lute's runtime gives a script. Lute opens every Luau library and then removes `getfenv` and `setfenv` (`setupState` in Lute's `runtime.cpp`, pinned at v1.0.0), so neoc now offers `os`, `debug`, `vector`, `integer` and `gcinfo` as well as the libraries it already had. This [supersedes the 2026-12-04 entry](2026-12-04-what-the-host-supplies.md): `os` is a table now, not nil.

```sh
neoc run --no-prompt -e 'print(type(os), type(debug), type(io), os.clock() >= 0)'
# table   table   nil   true
```

This holds for every `neoc run` engine, workers included:

- **What came back reaches nothing outside the VM.** Luau's `os` has only `clock`, `date`, `difftime` and `time`; its `debug` has only `info` and `traceback`. Reading an environment variable or a file still needs `std:env` or `std:fs`, granted.
- **What stays absent, as in Lute:** `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `module`, `collectgarbage` (Luau's VM has none; the one mlua adds is removed), `string.dump` and `io`. *Superseded on `collectgarbage` by [collectgarbage beyond Lute](2026-12-07-collectgarbage-beyond-lute.md): neoc offers Luau's command-line `collectgarbage`.*
- **`coroutine.close` stays absent although Lute has it.** Closing the thread of a `std:task` task makes its `await` report `failed: coroutine is non-resumable` rather than a cancellation. It returns when `task` runs on real threads ([story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md), step 8). *Superseded by [threads in Lute's order](2026-12-06-threads-run-in-lutes-order.md): `coroutine.close` is back.*
- **The built-ins are read-only.** `string.x = 1`, `_G.x = 1` and `os.time = nil` raise "attempt to modify a readonly table". A script's own global (`x = 1`, or `print = myprint`) belongs to the script and shadows the built-in. Each module required by path (`./util`, `@std/...`) has a global table of its own over the built-ins, as Lute runs each module on its own thread: a module's `leaked = 1` is nil in the script, and the script's `print = myprint` leaves Lute's `@std` printing with the built-in. A module the Lua 5.1 loader finds by name shares the script's globals, as in Lua 5.1. `getmetatable("")` returns the read-only string metatable, as in Lute; it used to return `"locked"`.
- **`package` stays writable.** It is Lua's module table, and Lute has none. Unlike Lute, neoc does not mark the environment as safe for Luau's fast paths: in safe mode, Luau resolves `package.path` once when a chunk loads, so a chunk that set it would keep reading the old value.

In practice, a Lute script that times work with `os.clock()`, or records a failure with `debug.info`, runs unchanged. Lute's `@std/test` now records failed cases on neoc: `tests/std/process.test.luau` names its first failing case instead of reporting that failures went unrecorded. A script that stored values in `_G.name` must use a plain global (`name = value`) instead. That matches Lute.

NeoCloud apps get the same libraries, because their engine starts from the same base. Their built-ins are not made read-only: their modules run on the app's globals as before, and a `std:thread` worker an app starts keeps writable built-ins too. A `neoc run` worker's built-ins are read-only like its parent's.

Evidence: the acceptance scenarios tagged `@ac-3` in [feature 001](../../../crates/neoc/features/001-run-with-only-allowed-modules.feature), the engine tests `the_built_ins_are_lutes` and `the_built_ins_are_read_only_as_in_lute` in `crates/neoc-vm-core/src/engine.rs`, and the package tests `a_module_required_by_path_has_globals_of_its_own`, `lutes_std_sees_the_original_print` and `a_worker_follows_its_parents_read_only_choice` in `crates/neoc-vm-core/src/package.rs`.
