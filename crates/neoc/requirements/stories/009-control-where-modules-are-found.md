---
type: story
importance: "Must have"
---

# Control where modules are found, the Lua way

> **Superseded 2026-12-06** by [decision 027](../decisions/027-resolve-modules-by-luau-require-by-string.md). Its criteria describe what ships today and will be removed with the Lua 5.1 loader.

As a product engineer, I want to point neoc at my libraries the way Lua does, so that I can reuse a library from another folder with a variable or one line and nothing neoc-specific.

## Acceptance criteria

- `package.path` starts as the value of `LUA_PATH`, and a `;;` in it stands for the default path. An empty `LUA_PATH` is an empty path.
- `package.cpath` starts as the value of `LUA_CPATH`, with `;;` standing for the default `./?.so;./?.dylib` (`./?.dll` where there is no Unix).
- With neither variable set, `package.path` is `./?.luau;./?.lua;./?/init.luau;./?/init.lua`.
- A script that assigns `package.path` or `package.cpath` changes where the next `require` looks.
- `LUA_PATH="../text_utils/?.luau;;" neoc run main.luau` loads `text_utils` from the sibling folder and still finds the script's neighbours.
- `package.loaded`, `package.preload`, `package.loaders` (four loaders: preload, Lua, C, all-in-one), `package.loadlib` and `package.seeall` exist and behave as in the Lua 5.1 manual §5.3.
- `neoc.json` has no key that changes search paths, and there is no neoc-specific environment variable for them.
- In a package or a compiled executable, the folder where its native libraries were extracted comes first on `package.cpath`, before `LUA_CPATH`.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8.

## Notes

This is the decision recorded in [Follow Lua 5.1 module loading exactly](../decisions/006-follow-lua-51-module-loading-exactly.md). Where the product departs from §5.3 (the extensions, `init.*`, the path check) the departures are open question 10.

## Related

- Design: [Native module contract](../designs/004-native-module-contract.md)
