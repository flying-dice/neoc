---
type: decision
decided_on: 2026-12-02
---

# Follow Lua 5.1 module loading exactly

> **Superseded 2026-12-06** by [Resolve modules by Luau's require-by-string rules, as Lute does](027-resolve-modules-by-luau-require-by-string.md). Kept as a record.

`require` and `package` follow the Lua 5.1 manual §5.3: `package.loaded`, `package.loaders` (preload, Lua, C, all-in-one), `package.path`, `package.cpath`, `LUA_PATH` and `LUA_CPATH` with `;;`, scripts may reassign `package.path` and `package.cpath`, `luaopen_` naming and the hyphen rule. No invented conventions: no config keys for search paths, no extra environment variables, no special folders. The default path also covers `.luau`.

## Rationale

People who write Lua for other hosts (for example DCS World hooks) already know this mechanism, and their libraries work unchanged. Every convention neoc invented would be one more thing to learn and one more thing that differs from Lua. The `.luau` extension is the one deliberate addition.

## Related

- Story: [Require my own Luau files](../stories/008-require-my-own-luau-files.md)
- Story: [Control where modules are found, the Lua way](../stories/009-control-where-modules-are-found.md)
- Story: [Use a native module](../stories/010-use-a-native-module.md)
