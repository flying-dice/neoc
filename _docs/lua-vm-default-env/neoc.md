# What a neoc script starts with

A script starts with the Luau globals and libraries Lute offers ([journal](log/2026-12-06-lutes-built-ins-read-only.md)). It has the base functions, including `newproxy`, `typeof` and `gcinfo`, and the libraries `math`, `string`, `utf8`, `table`, `buffer`, `bit32`, `coroutine`, `os`, `debug`, `vector` and `integer`. Luau's `os` only tells the time (`clock`, `date`, `difftime`, `time`), and its `debug` only has `info` and `traceback`. Neither library reaches the machine.

`print` writes to standard output. The VM provides `require` and `package` for loading modules. Host facilities come through those modules. For example, after granting `@neoc/env`, read a process environment variable with `require("@neoc/env").var("NAME")`.

Lute does not offer `io`, `load`, `loadstring`, `dofile`, `loadfile`, `getfenv`, `setfenv`, `collectgarbage` or `string.dump`, so neoc leaves them out too. `coroutine.close` is there, as in Lute; closing a `@neoc/task` task's thread ends the task as cancelled ([journal](log/2026-12-06-threads-run-in-lutes-order.md)).

Threads run in Lute's order: `task.spawn` runs a thread inside the call until it first waits, `task.defer` queues it, and whenever a thread waits (a timer, a file, a child process) the next ready one runs. Timers fire in the order they were set. A run lasts until no work is left: threads still waiting when your script returns run to their end, so cancel a task you no longer want; cancelling it, or closing its thread, lets go of what it waited on at once (a child process is killed). A script error ends the run at once, and a thread that fails is reported once, when it fails, and makes the run exit 1. Ctrl-C or SIGTERM ends a run with status 130 or 143, unless the script waits on `require("@neoc/workers").on_shutdown():wait()`, which lets it clean up first; a second signal ends it at once ([journal](log/2026-12-06-threads-run-in-lutes-order.md)).

A module may wait at its top level, whether `require` finds it by path or by name, and two threads that require it meanwhile share its one run. Lute refuses a module that waits, so avoid it in code that must also run on Lute. Where a script cannot yield (a `table.sort` comparator, a `string.gsub` callback, a metamethod), an `@lute/fs`, `@lute/io` or `@lute/process` call that waits raises "attempt to yield across metamethod/C-call boundary", as in Lute ([journal](log/2026-12-06-threads-run-in-lutes-order.md)).

The built-ins are read-only, as in Lute. `string.x = 1` and `_G.x = 1` raise "attempt to modify a readonly table". A global you set yourself (`x = 1`, or `print = myprint`) belongs to your script and shadows the built-in. Each module you `require` by path (`require("./util")`, `require("@std/test")`) gets a global table of its own over the built-ins, as in Lute: a global it sets does not reach your script, and your `print = myprint` does not reach it. A module found by name through `package.path` (`require("util")`) shares your script's globals, as Lua 5.1's modules do. `package` stays writable, so `package.path` and `package.preload` can be changed.

Try this without granting any modules:

```sh
neoc run --no-prompt -e 'print(type(math), type(os), type(io), pcall(function() string.x = 1 end))'
# table   table   nil   false   ...attempt to modify a readonly table
```

Every argument after the script appears in `_NEOC_ARGS`, indexed from 1, as written: `neoc run main.luau a --allow b` gives `a`, `--allow`, `b`, as `lute run` does. With no arguments that global is nil, so use `local args = _NEOC_ARGS or {}` when you want to iterate over it. Put neoc's flags before the script ([decision 037](../../crates/neoc/requirements/decisions/037-arguments-after-the-script-are-the-scripts.md)). The main chunk's `...` holds the same invocation, what was run first (`main.luau`, `a`, `--allow`, `b`), with no frame of neoc's below it. An uncaught error prints as Lute prints it: the message, `stacktrace:` and your frames, the script named `./main.luau`; a local function called once is inlined and has no frame of its own, as under Lute, and a failed `assert` with a string message carries the caller's position ([journal](log/2026-12-07-a-script-runs-as-lute-run-runs-it.md)).

[Journal: a script runs as lute run runs it](log/2026-12-07-a-script-runs-as-lute-run-runs-it.md) · [Journal: threads in Lute's order](log/2026-12-06-threads-run-in-lutes-order.md) · [Journal: Lute's built-ins, read-only](log/2026-12-06-lutes-built-ins-read-only.md) (superseded on `coroutine.close`) · [Journal: what the host supplies](log/2026-12-04-what-the-host-supplies.md) (superseded on `os`) · [Script environment contract](../../crates/neoc/requirements/stories/001-run-with-only-allowed-modules.md)
