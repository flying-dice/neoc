# text_utils

A Luau library for neoc and NeoCloud, written with `neoc init --kind luau-lib`.

```lua
local text_utils = require("text_utils")
text_utils.slugify("Héllo, Wörld!")       -- "hello-world"
text_utils.truncate("The quick brown fox", 10)   -- "The quick…" (counts graphemes, so an emoji is one)
text_utils.word_count("The quick brown fox")     -- 4
```

It is one file, `text_utils.luau`. A library of several files is a folder instead: `text_utils/init.luau` is the module
and `text_utils/helpers.luau` is `require("text_utils.helpers")`. It needs one neoc module, `lib:unicode`, and **whoever
uses the library must allow it** (neoc `"allow"`, NeoCloud `"apis"`): the library's file needs no permission, but what it
requires does.

```sh
neoc run example.luau            # uses the library
neoc run text_utils.test.lua     # its test (neoc.json allows lib:test)
```

## In neoc

`require("text_utils")` is Lua's `require` (manual §5.3): it tries `package.path` templates, where `?` is the module
name. `package.path` starts as `LUA_PATH` (a `;;` in it stands for the default `./?.luau;./?.lua;./?/init.luau;./?/init.lua`).
A program reaches the library in any of these ways:

```sh
cp ../text_utils/text_utils.luau .                          # beside the script: the default path finds it
LUA_PATH="../text_utils/?.luau;;" neoc run main.luau        # from the environment
```

```lua
package.path = "../text_utils/?.luau;" .. package.path      -- or in the script itself, before the require
```

[`greeter-app`](../greeter-app) uses the environment variable. Whoever runs the program allows `lib:unicode` in its
`neoc.json` (or `--allow lib:unicode`).

### A single file: `neoc bundle`

```sh
LUA_PATH="../text_utils/?.luau;;" neoc bundle main.luau -o app.luau
```

writes one `.luau` holding the script **and every Luau file it requires** (this library included), found by
`package.path`. Each becomes a `package.preload` entry, so `neoc run app.luau` needs no `LUA_PATH`; `std:`, `lib:` and
`vnd:` requires still go to the host, so `lib:unicode` still has to be allowed. Native libraries are never inside a
bundle. To hand the library on by itself, send `text_utils.luau` (or zip the folder): the receiver puts it on a path as
above.

## In NeoCloud

An app `require`s its own files from memory (no file system), by the same `package.path`: `./?.luau` is the app's root.
There is nothing special about a library, it is a neighbour:

1. **Ship it inside the app.** Put `text_utils.luau` in the app's folder (or `.zip` / `.tar.gz`) and `require("text_utils")`.
   A Luau file needs no grant and no entry in `apis`.
2. **Or bundle it in**, so the library has one copy: `LUA_PATH="../text_utils/?.luau;;" neoc bundle main.luau -o app.luau`
   (run beside the app's `neocloud.json`, which goes into the bundle's header), then `neocloud deploy app.luau`.
   [`neocloud-demo`](../neocloud-demo) does this.
3. **Declare what it uses**: the app's `neocloud.json` must list `lib:unicode` in `"apis"`, and the app must be granted
   it (`neocloud deploy --grant-declared`, or the console's Environment page). Without that the app fails at the
   library's `require("lib:unicode")` with *isn't granted to <app>*.
