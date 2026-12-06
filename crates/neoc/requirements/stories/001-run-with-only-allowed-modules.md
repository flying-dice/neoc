---
type: story
importance: "Must have"
---

# Run a script with only the modules it was allowed

As a product engineer, I want a script to load only the modules I allowed, so that I can run code I did not write without it quietly reaching the file system, the network or the machine.

## Acceptance criteria

- A script that uses only Luau and no `require` runs with no permission and no prompt.
- A script that requires `std:fs` without it being allowed cannot read or write a file until the module is allowed.
- The globals that would bypass the module system are absent (`load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `module`, `collectgarbage`, `gcinfo`, `string.dump`, `coroutine.close`, and the libraries `io`, `os`, `debug`, `vector`, `integer`), so a script cannot reach an unallowed capability except through `require`. `newproxy` and `utf8` stay: Luau's `newproxy` makes only an empty userdata and `utf8` is string functions, Lute offers both, and Lute's `@std/json` needs them ([story 031](031-use-lutes-json-library-unchanged.md)).
- Permission is per module (`lib:http`, `std:fs`, a native library): allowing `lib:http` does not allow `lib:json`.
- The first `require` of an unallowed module is the moment permission is decided; looking a name up without loading it asks nothing.
- A module that is allowed loads for the run without any further check, however often it is required.

**Status today:** met 1, 2, 3, 4, 5, 6. The list in criterion 3 is the engine's own and is repeated in the [built-in module catalogue](../designs/006-built-in-module-catalogue.md#globals-a-script-does-not-have).

## Notes

Allowing a module trusts the script with everything that module can do. This is a consent mechanism, not an operating system sandbox (see [Deny modules by default](../decisions/002-deny-modules-by-default.md)). A worker the script starts gets the same rules ([Workers never get more than the script that started them](025-workers-inherit-permissions.md)).

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Built-in module catalogue and the script environment](../designs/006-built-in-module-catalogue.md)
