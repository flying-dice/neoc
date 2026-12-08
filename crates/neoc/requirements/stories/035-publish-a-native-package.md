---
type: story
importance: "Must have"
---

# Publish a native package

As a native module author, I want to publish my module once with a binary for each target, so that anyone can install it and build their app for any target I support, and nobody downloads my Rust source to use it.

## Acceptance criteria

1. The package's manifest names its native module and, once released, its ABI and one binary per target, each with a URL and checksum (design 009).
2. Releasing refuses, before anything is published, a binary of the wrong format or architecture for its target, one that carries no neoc module ABI, one that links a library outside its target's system base, binaries built for different ABIs, and a Windows binary (decision 009).
3. Only artifacts are published: the package (its Luau, its types and its filled-in manifest) and the binaries. NeoC's existing per-target release archives (`native-module-release`) are usable as the binaries.
4. A published version is immutable: re-running a release with the same bytes changes nothing, and a release that would replace a published package or binary with different bytes is refused, so a lock that pins its URL and checksum keeps working.
5. The published package is installable by the installer of the Lute NeoC pins, from an immutable revision that installer can fetch, directly and as a transitive dependency.
6. The publisher and the install path have executable coverage that runs before anything is published: a dry run of the real publisher, a clean install of its output, a refused bad artifact and an unchanged retry.
7. A Luau package that depends on a native package names it as a dependency; installing it brings the native package in, and the Luau package ships no binaries.
8. After installing, one step gives the developer the aliases, each importer's own as it named them (an alias may differ from the package's name), and this machine's binary, so `neoc run main.luau` works in the project folder, and pins every target's binary in `neoc.lock.json`.

**Status today:** not met. The Python prototype in [`tooling/packaging-poc`](../../../../tooling/packaging-poc/README.md) demonstrates 1, 2, 3, 7 and 8 against its own local artifact host (transcript steps 0, 1, 10 and 11), with Lute v1.0.0's Loom installing from that host; the Mach-O linkage check is not written. 4, 5 and 6 have no evidence: the real publisher (NeoC's `native-module-release` workflow) is unchanged, and the installer will follow the newer Lute NeoC aligns with. Jira: [NEOC-755](https://flying-dice.atlassian.net/browse/NEOC-755).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- Story: [Develop, bench and release my native module at one NeoC version](029-develop-a-native-module-at-one-neoc-version.md)
