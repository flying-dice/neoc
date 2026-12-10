---
type: story
importance: "Must have"
---

# Publish a native package

As a native module author, I want to publish my module once with a binary for each target, so that anyone can install it and build their app for any target I support, and nobody downloads my Rust source to use it.

## Acceptance criteria

1. *Deferred.* The package's manifest names its native module and, once released, its ABI and one binary per target, each with a URL and checksum (design 009).
2. Releasing refuses, before anything is published, a binary of the wrong format or architecture for its target, one that carries no neoc module ABI, one that links a library outside its target's system base, binaries built for different ABIs, and a Windows binary (decision 009).
3. A release publishes one archive per target, each with its `.sha256`: the library, its types and a `manifest.json`. These are NeoC's existing per-target release archives, from `native-module-release`. Nobody needs the Rust source to use them.
4. A published version is immutable: re-running a release with the same bytes changes nothing, and a release that would replace a published package or binary with different bytes is refused, so a lock that pins its URL and checksum keeps working.
5. *Deferred.* The published package is installable by the installer of the Lute NeoC pins, from an immutable revision that installer can fetch, directly and as a transitive dependency.
6. The publisher and the install path have executable coverage that runs before anything is published: a dry run of the real publisher, a clean install of its output, a refused bad artifact and an unchanged retry.
7. A Luau package that depends on a native package names it as a dependency; installing it brings the native package in, and the Luau package ships no binaries.
8. The package's README gives the manual steps that make `neoc run main.luau` work after installing: the alias line, and commands that download this machine's binary, check its sha256 and put it where the alias points. NeoC runs no step of its own (design 009, Developing).

**Status today:** not met.

- **8 is met** by simd_json's README ("Get the library", [neoc-vnd-simd-json#4](https://github.com/flying-dice/neoc-vnd-simd-json/pull/4)). neoc-rc's CI follows those steps in a fresh project on Linux x86-64, Linux arm64 and macOS arm64 ([neoc-rc#1](https://github.com/flying-dice/neoc-rc/pull/1)).
- **7 holds for installing source:** Loom installs neoc-rc's dependency on simd_json, and neoc-rc ships no binaries. Loom installs simd_json's Rust source too, which is unused.
- **3 is met** by simd_json's v0.1.0 release: four per-target archives, each with its `.sha256`.
- **2:** the Python prototype in [`tooling/packaging-poc`](../../../../tooling/packaging-poc/README.md) demonstrates it against its own local artifact host (transcript steps 0 and 1). Its Mach-O linkage check is not written, and the current native release workflow checks target format, architecture, ABI, exports and system linkage with `neoc module check --for-release` before packaging.
- **4 is met for GitHub Releases.** The release job refuses replacement, and the author command refuses a tag already assigned to another commit. [Release contract tests](../../../../scripts/native-module-release-health.test.py)
- **6 has checks for the GitHub path.** The host acceptance fixture builds and installs tagged output and retries the same publish. The release contract suite exercises the actual upload steps against local good and bad artifacts. [Author workflow](041-author-a-package.md)
- **1 and 5 remain deferred.** GitHub installation uses the release archive and checksum asset names. A binary URL index in the source manifest and resolving native assets through the pinned Lute package manager are separate work.

Jira: [NEOC-762](https://flying-dice.atlassian.net/browse/NEOC-762), [NEOC-763](https://flying-dice.atlassian.net/browse/NEOC-763) (epic [NEOC-759](https://flying-dice.atlassian.net/browse/NEOC-759)).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- Story: [Develop, bench and release my native module at one NeoC version](029-develop-a-native-module-at-one-neoc-version.md)
