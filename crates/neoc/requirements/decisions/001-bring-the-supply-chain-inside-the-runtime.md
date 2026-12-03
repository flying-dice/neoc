---
type: decision
decided_on: 2026-12-02
---

# Bring the supply chain inside the runtime

neoc ships a rich library of modules backed by popular Rust crates, so the Luau environment holds only business logic. Core engineers build abstract platform modules; product engineers iterate quickly on top of them.

## Rationale

Product engineers and home-lab users should not carry a pile of dependencies in every small idea. The same library serves a home lab ("all the usual home-labbing goodness without a million dependencies in every little random idea") and a platform team. Native modules ([Let people bring native modules](007-let-people-bring-native-modules.md)) let a team extend the library with its own Rust crates.

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Use the built-in modules for common needs](../stories/018-use-built-in-modules.md)
