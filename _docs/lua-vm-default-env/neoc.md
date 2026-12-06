# What a neoc script starts with

A script starts with the Luau globals and libraries Lute offers ([journal](log/2026-12-06-lutes-built-ins-read-only.md)). It has the base functions, including `newproxy`, `typeof` and `gcinfo`, and the libraries `math`, `string`, `utf8`, `table`, `buffer`, `bit32`, `coroutine`, `os`, `debug`, `vector` and `integer`. Luau's `os` only tells the time (`clock`, `date`, `difftime`, `time`), and its `debug` only has `info` and `traceback`. Neither library reaches the machine.

`print` writes to standard output. The VM provides `require` and `package` for loading modules. Host facilities come through those modules. For example, after granting `std:env`, read a process environment variable with `require("std:env").var("NAME")`.

Lute does not offer `io`, `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `collectgarbage` or `string.dump`, so neoc leaves them out too. Lute does offer `coroutine.close`, but neoc keeps it out for now: closing a `std:task` task's thread would report the task as failed rather than cancelled.

The built-ins are read-only, as in Lute. `string.x = 1` and `_G.x = 1` raise "attempt to modify a readonly table". A global you set yourself (`x = 1`, or `print = myprint`) belongs to your script and shadows the built-in. Each module you `require` by path (`require("./util")`, `require("@std/test")`) gets a global table of its own over the built-ins, as in Lute: a global it sets does not reach your script, and your `print = myprint` does not reach it. A module found by name through `package.path` (`require("util")`) shares your script's globals, as Lua 5.1's modules do. `package` stays writable, so `package.path` and `package.preload` can be changed.

Try this without granting any modules:

```sh
neoc run --no-prompt -e 'print(type(math), type(os), type(io), pcall(function() string.x = 1 end))'
# table   table   nil   false   ...attempt to modify a readonly table
```

Arguments after `--` appear in `_NEOC_ARGS`, indexed from 1. With no arguments that global is nil, so use `local args = _NEOC_ARGS or {}` when you want to iterate over it. Put CLI flags before the separator.

[Journal: Lute's built-ins, read-only](log/2026-12-06-lutes-built-ins-read-only.md) · [Journal: what the host supplies](log/2026-12-04-what-the-host-supplies.md) (superseded on `os`) · [Script environment contract](../../crates/neoc/requirements/stories/001-run-with-only-allowed-modules.md)
