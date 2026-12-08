---
type: story
importance: "Should have"
---

# Embed the runtime with my own policy and source

As a core engineer, I want to host neoc's loading in my own program with my own permission policy and file source, so that a platform such as NeoCloud applies its own rules without a second module system.

## Acceptance criteria

- An embedder chooses which built-in modules the `@neoc` mount offers (`PackageConfig::allowing`); one it does not offer is not there.
- An embedder supplies a policy that is asked for the module name and the call site as a module is about to load, and for a native library as it is about to open, and that either permits or gives a reason for refusing.
- An embedder supplies where Luau files are read from (the file system, memory, or its own); `./` in `package.path` is that source's root.
- With no source supplied, no Luau file is read.
- Native code loads only when the embedder supplies a native loader.
- An embedder that carries its own configuration can supply the value `LUA_PATH` would give. There is no `package.cpath` and no library search path to supply: an embedder's native libraries are reached by a path or an alias, where its source puts them on the file system.
- A worker the script starts is built with the same choices as the script.

**Status today:** met 1, 2, 3, 4, 5, 6, 7. Criterion 6 changed when neoc's bare-name `package.cpath` lookup was retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)): `LUA_CPATH` is no longer read for an embedder.

## Related

- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
- Story: [Workers never get more than the script that started them](025-workers-inherit-permissions.md)
