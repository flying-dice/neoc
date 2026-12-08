---
type: decision
decided_on: 2026-12-02
---

# Let people bring native modules, checked for version

A user writes an mlua module, as they already do for DCS World with Lua 5.1's C API, and `require`s it through `package.cpath`. neoc checks the module's version compatibility and refuses a mismatch with how to fix it.

## Rationale

Native modules are how a core engineer exposes any Rust crate to Luau (see [Bring the supply chain inside the runtime](001-bring-the-supply-chain-inside-the-runtime.md)). A mismatch that crashes the process is the worst failure a platform can offer, so it is checked before any library code runs.

## Amended by decision 033 (8 December 2026)

A native module is no longer required through `package.cpath`: a `.luaurc` alias or a relative path reaches it, as [decision 033](033-native-modules-are-required-through-luau-aliases.md) has it. The version check is unchanged.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Refuse a native module built for another neoc](../stories/011-refuse-a-native-module-built-for-another-neoc.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
