---
type: decision
decided_on: 2026-12-02
---

# Offer four project kinds

`neoc init` knows four kinds: app (runnable Luau), Luau library (a module others require, its file named after the package), Rust library (a native module), and app + Rust (a Luau app with its own native module: script and library together).

## Rationale

These are the four things people build on neoc. Each starts from files that run or build, with the footguns of that kind explained.

## Related

- Story: [Start a project of the right kind](../stories/012-start-a-project.md)
- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Design: [neoc init flow](../designs/003-neoc-init.md)
