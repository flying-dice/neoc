# greeter-app

A neoc app (`neoc init --kind app`) that uses the Luau library [`text_utils`](../text_utils) from the folder beside it.

```sh
LUA_PATH="../text_utils/?.luau;;" neoc run main.luau                         # hello from The Greeter App, Version Één: the-greeter-app-version-een (5 words, "The Greeter…")
LUA_PATH="../text_utils/?.luau;;" neoc run --allow @neoc/test greet.test.lua   # the test
```

## In neoc

- `main.luau` requires `greet` (`greet.luau`, a neighbour, found by the default `package.path`), which requires
  `text_utils`.
- `neoc.json` is only `"allow": ["@neoc/unicode"]`: the permission `text_utils` needs. For `neoc run main.luau` it is what you allow; for a
  package (`neoc run <dir>`, `app.zip`) it is a request that you confirm once.
- `text_utils` is found by Lua's own mechanism. `package.path` starts as `LUA_PATH`, and a `;;` in it stands for the
  default (`./?.luau;./?.lua;./?/init.luau;./?/init.lua`), so `LUA_PATH="../text_utils/?.luau;;"` puts the library
  first and keeps the neighbours. Three equal ways to do it: that variable; a line at the top of `main.luau`,
  `package.path = "../text_utils/?.luau;" .. package.path` (what a DCS hook does); or copying `text_utils.luau` next to
  `main.luau`.
- `LUA_PATH="../text_utils/?.luau;;" neoc bundle main.luau -o greeter.luau` writes one file with `text_utils` inside
  (each bundled module becomes a `package.preload` entry); `neoc run --allow @neoc/unicode greeter.luau` runs it on its
  own, with no `LUA_PATH`.
- To share the app: `neoc run <dir>`, or a `.zip` / `.tar.gz` of the folder (`neoc run app.zip`). The first run asks you to confirm `@neoc/unicode` (without a terminal: `--allow @neoc/unicode`). An archive must
  contain every file it needs, so for the library either copy it in or bundle first.

## In NeoCloud

An app for NeoCloud also needs a `neocloud.json` and uses `neocloud:*` modules instead of `print`: see
[`neocloud-demo`](../neocloud-demo), which is this idea as an HTTP endpoint. There the library is just a neighbour file,
put into the app by bundling.
