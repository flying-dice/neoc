---
type: decision
decided_on: 2026-12-02
---

# Cargo builds native releases on the author’s runners

Local app and runtime commands do not run Cargo. The explicit native `neoc github publish` action requests `cargo build --release` on the GitHub release runners. The author chooses this action after sharing the crate. See [story 041](../stories/041-author-a-package.md). `neoc init` dumps the right files into the project so that cargo works, modelled on `flying-dice/dcs-studio`: one name across package, lib and Lua module, plain mlua, and comments that explain footguns.

## Rationale

Building Rust is cargo's job and people already have opinions about toolchains, targets and caches. neoc stays small and predictable, and a build never surprises anyone by what neoc did.

## Related

- Story: [Start a project of the right kind](../stories/012-start-a-project.md)
- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Design: [neoc init flow](../designs/003-neoc-init.md)
