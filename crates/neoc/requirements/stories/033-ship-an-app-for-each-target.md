---
type: story
importance: "Must have"
---

# Ship an app for each target

As an app developer, I want to name the NeoC release and the platforms I target and build once, so that I get one sealed file per platform that runs there with nothing to install and nothing to resolve.

## Acceptance criteria

1. The project manifest names the NeoC release the app targets, its entry, its grants and its targets (`linux_x64`, `linux_arm64`, `macos_arm64`, `windows_x64`); `neoc build` writes `dist/<name>-<version>-<target>.app.ntar` for each target, optionally gzip-compressed.
2. The archive holds the app's files, each package's Luau and types, each native package's binary for that target, the app's and each package's `.luaurc`, with every importer's aliases as it named them, pointing inside the archive (the project's own aliases kept) and `ntar.json` (design 009).
3. `ntar.json` records every built-in module the app and its packages require, with the package (or `app`) that requires each; a deprecated one is warned about, naming the package.
4. For a target, the build writes nothing and names the package and target when: a package has no binary for it; the target is `windows_x64` and the app has a native package (decision 009); a binary's checksum differs from the sha256 the developer gave for it; a binary is the wrong format or architecture for the target; it was built for another ABI than the targeted NeoC's; or it links a library outside the target's system base.
5. A pure-Luau app builds for every target, `windows_x64` included.
6. The same inputs give a byte-identical archive.
7. Building fetches only the binaries the lock names and never runs cargo.

**Status today:** not met in neoc. The behaviour is demonstrated by the Python prototype in [`tooling/packaging-poc`](../../../../tooling/packaging-poc/README.md), not by neoc, in its transcript: 1, 2, 5 and 6 (steps 2, 4, 6 and 11); 3 (step 5); 4 for a missing binary, Windows, a changed checksum, the wrong format, the wrong architecture, another ABI and a Linux library outside the base (steps 0, 2, 8, 8b, 9 and 11), with the Mach-O and PE linkage checks not written; 7 (it fetches only pinned URLs and runs no cargo). Jira: [NEOC-764](https://flying-dice.atlassian.net/browse/NEOC-764), [NEOC-765](https://flying-dice.atlassian.net/browse/NEOC-765), [NEOC-766](https://flying-dice.atlassian.net/browse/NEOC-766) (epic [NEOC-759](https://flying-dice.atlassian.net/browse/NEOC-759)).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
