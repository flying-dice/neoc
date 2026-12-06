---
type: decision
decided_on: 2026-12-06
---

# Resolve modules by Luau's require-by-string rules, as Lute does

Decided by the product owner, 6 December 2026. `require` takes a path string and resolves it by Luau's [require-by-string](https://rfcs.luau.org/new-require-by-string-semantics.html) rules as Lute implements them: `./` and `../` relative to the requiring file, `@self`, and aliases ([RFC](https://github.com/luau-lang/rfcs/blob/master/docs/require-by-string-aliases.md)) from `.luaurc` and `.config.luau`. `@std`, `@lute` and `@batteries` are Lute's; `@neoc` is neoc's own. This supersedes [Follow Lua 5.1 module loading exactly](006-follow-lua-51-module-loading-exactly.md): `package.path`, `package.cpath`, `LUA_PATH`, `LUA_CPATH` and the Lua 5.1 loaders no longer decide what `require` finds.

The lesson of decision 006 stands: follow the target runtime's rules exactly and invent no lookup conventions of neoc's own.

## Rationale

Lute code is written against these rules, so they are the compatibility promise. The resolver already exists as Luau's own `Require` library, which mlua 0.12 (neoc's binding) ships, so neoc can use the reference implementation rather than keep its own.

## Related

- Story: [Use Lute's JSON library unchanged](../stories/031-use-lutes-json-library-unchanged.md)
- Superseded story: [Control where modules are found, the Lua way](../stories/009-control-where-modules-are-found.md)
- Changed story: [Require my own Luau files](../stories/008-require-my-own-luau-files.md)
