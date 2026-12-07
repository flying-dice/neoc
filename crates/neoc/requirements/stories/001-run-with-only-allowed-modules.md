---
type: story
importance: "Must have"
---

# Run a script with only the modules it was allowed

As a product engineer, I want a script to load only the modules I allowed, so that I can run code I did not write without it quietly reaching the file system, the network or the machine.

## Acceptance criteria

- A script that uses only Luau and no `require` runs with no permission and no prompt.
- A script that requires `@neoc/fs` without it being allowed cannot read or write a file until the module is allowed.
- A script starts with the globals and libraries Lute's runtime offers, and only those, so a script cannot reach an unallowed capability except through `require`. Present: the base functions (`gcinfo`, `newproxy` and `typeof` among them) and the libraries `coroutine`, `table`, `string`, `utf8`, `math`, `bit32`, `buffer`, `os`, `debug`, `vector` and `integer`, none of which reaches the file system, the network or the process (Luau's `os` is `clock`, `date`, `difftime` and `time`; its `debug` is `info` and `traceback`). Absent, as in Lute: `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `module`, `string.dump` and `io`. One global goes beyond Lute, which has none ([decision 038](../decisions/038-collectgarbage-is-offered-beyond-lute.md)): `collectgarbage`, with the options of Luau's command line. `collectgarbage()` and `collectgarbage("collect")` run a full collection and return nothing, `collectgarbage("count")` returns the heap in whole KiB, and any other option raises `collectgarbage must be called with 'count' or 'collect'`. `coroutine.close` is there, as in Lute: a `@neoc/task` task whose thread a script closes ends as cancelled ([story 030](030-run-my-lute-project-unchanged.md), step 8). The built-ins are read-only as in Lute: writing a library's field or a field of `_G` raises "attempt to modify a readonly table", and a script's own global (`x = 1`, `print = f`) is the script's and shadows the built-in. Each module `require` loads by path (`./mod`, `@std/...`) has a global table of its own over the built-ins, as Lute gives each module its own thread: its globals do not reach the script, and the script's do not reach it. `package` stays writable: it is Lua's, and Lute has none.
- Permission is per module (`@neoc/http`, `@neoc/fs`, a native library): allowing `@neoc/http` does not allow `@neoc/json`.
- The first `require` of an unallowed module is the moment permission is decided; looking a name up without loading it asks nothing.
- A module that is allowed loads for the run without any further check, however often it is required.
- A script's own globals never break the modules it requires: a script that shadows a built-in library first (`coroutine = {}`) still uses every module that waits, a built-in module's functions, methods and stream reads (`@neoc/task`'s `wait` and a task's `await`, `@neoc/csv`'s `rows():next()`) and a Lute module's (`@lute/task`'s `wait`, `@lute/vm`'s `create` and the functions of the child it returns), because neoc makes them over the built-ins as they were before the script ran.

**Status today:** met 1, 2, 3, 4, 5, 6, 7. The lists in criterion 3 are the engine's own (`STRIPPED_GLOBALS` and `make_bare_engine` in `neoc-vm-core`), and the [built-in module catalogue](../designs/006-built-in-module-catalogue.md#globals-a-script-does-not-have) matches them.

## Notes

Allowing a module trusts the script with everything that module can do. This is a consent mechanism, not an operating system sandbox (see [Deny modules by default](../decisions/002-deny-modules-by-default.md)). A worker the script starts gets the same rules ([Workers never get more than the script that started them](025-workers-inherit-permissions.md)).

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Built-in module catalogue and the script environment](../designs/006-built-in-module-catalogue.md)
- Decision: [`collectgarbage` is offered beyond Lute](../decisions/038-collectgarbage-is-offered-beyond-lute.md)
