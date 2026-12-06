---
type: story
importance: "Must have"
---

# Split an app across files

As an app developer, I want to `require` my neighbouring files by name, so that I can organise code like any Lua project.

## Acceptance criteria

- `require("util")` finds `util.luau` at the app root, with no setting: the templates in `package.path` are relative to the app root, as Lua 5.1 §5.3 has it. A file in a folder is its dotted path from the root (`require("lib.slug")` is `lib/slug.luau`), so `sub/a.luau` reaches `sub/b.luau` as `require("sub.b")`; a folder with `init.luau` is a module.
- A module runs once per VM however often it is required; a require cycle fails with an error naming the files.
- An app can change `package.path`, and an operator's `LUA_PATH` sets the starting value.
- No special folder and no manifest key is needed or offered for modules.
- Files need no grant: they can use only the modules the app was granted.

**Status today:** criteria 1, 2, 3, 4, 5 met (`test_010_split_files.py` checks once per VM, the cycle error naming the files, `package.path` changes and the operator's `LUA_PATH`; criterion 1 as written: modules are found from the app root, the way Lua 5.1 finds them).

Evidence from the code: (1) `require("lib.slug")` is `lib/slug.luau` and a file in a folder reaches its neighbour as `require("sub.b")`; `spec/neocloud/test_010_split_files.py` checks root files, dotted names, folder modules and the nested case.

## Notes

Follows Lua 5.1 §5.3: [Load modules the way Lua 5.1 does](../decisions/013-load-modules-as-lua-51-does.md).

Follows Lua 5.1 §5.3: [Load modules the way Lua 5.1 does](../decisions/013-load-modules-as-lua-51-does.md). Files are read from the revision in memory; there is no file system.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
