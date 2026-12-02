---
type: story
importance: "Must have"
---

# Split an app across files

As an app developer, I want to `require` my neighbouring files by name, so that I can organise code like any Lua project.

## Acceptance criteria

- `require("util")` finds `util.luau` next to the file that asks, with no setting; a folder with `init.luau` is a module.
- A module runs once per VM however often it is required; a require cycle fails with an error naming the files.
- An app can change `package.path`, and an operator's `LUA_PATH` sets the starting value.
- No special folder and no manifest key is needed or offered for modules.
- Files need no grant: they can use only the modules the app was granted.

**Status today:** criteria 1, 4, 5 met; criterion 2 partly met (once per VM is checked by `native.ts`; the cycle error is neoc's, and no NeoCloud check covers it); criterion 3 partly met (changing it is checked by the sandbox's own test; the operator's `LUA_PATH` is neoc's behaviour and is not checked here).

Evidence from the code: (1) `require("lib.slug")` is `lib/slug.luau`; `native.ts` checks siblings, dotted names and `init.luau`.

## Notes

Follows Lua 5.1 §5.3: [Load modules the way Lua 5.1 does](../decisions/013-load-modules-as-lua-51-does.md).

Follows Lua 5.1 §5.3: [Load modules the way Lua 5.1 does](../decisions/013-load-modules-as-lua-51-does.md). Files are read from the revision in memory; there is no file system.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
