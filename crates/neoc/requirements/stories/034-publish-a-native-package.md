---
type: story
importance: "Must have"
---

# Publish a native package

As a native module author, I want to publish my module once with a binary for each target, so that anyone can install it and build their app for any target I support, and nobody downloads my Rust source to use it.

## Acceptance criteria

1. The package's manifest names its native module and, once released, its ABI and one binary per target, each with a URL and checksum (design 009).
2. Releasing refuses a binary of the wrong format for its target, one that carries no neoc module ABI, one that is not self-contained, binaries built for different ABIs, and a Windows binary (decision 009).
3. Only artifacts are published: the package (its Luau, its types and its filled-in manifest) and the binaries. NeoC's existing per-target release archives (`native-module-release`) are usable as the binaries.
4. A Luau package that depends on a native package names it as a dependency; installing it brings the native package in, and the Luau package ships no binaries.
5. After installing, one step gives the developer the aliases and this machine's binary, so `neoc run main.luau` works in the project folder, and pins every target's binary in `neoc.lock.json`.

**Status today:** not met in neoc. NeoC's `native-module-release` workflow now also writes `neoc-<name>-<version>.package.zip` from the per-target archives (criteria 1 and 3, for modules with no Luau of their own; checked against simd_json's v0.1.0 archives, not yet run in a release). The proof of concept meets all five, with Lute v1.0.0's Loom as the installer, for `fast_hash` and for simd_json's published v0.1.0 release (steps 0, 1, 10 and 11). The installer will follow the Lute NeoC pins. Jira: [NEOC-755](https://flying-dice.atlassian.net/browse/NEOC-755).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/040-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- Story: [Develop, bench and release my native module at one NeoC version](029-develop-a-native-module-at-one-neoc-version.md)
