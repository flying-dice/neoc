---
type: story
importance: "Must have"
---

# Run an app archive

As an app developer or operator, I want an app that cannot run here to be refused with a plain message before any of it runs, the same way by `neoc run` and by NeoCloud.

## Acceptance criteria

1. `neoc run <file>.app.ntar[.gz]` reads `ntar.json` and refuses, before anything runs, an app built for another target (`this is a macos_arm64 app; this machine is linux_x64`), for another native ABI, or that requires a built-in module this runtime does not provide (`this app needs @neocloud/http (used by app), which only neocloud provides`).
2. NeoCloud makes the same check from the same code.
3. The first run asks once for the grants `ntar.json` requests and remembers the answer for the archive's checksum (decision 019); a compressed copy of the same archive does not ask again; flags and `-A` grant as usual.
4. The archive is unpacked once to a folder keyed by its checksum, and its native libraries load from there through their aliases (decision 014 as amended).
5. `neoc run` refuses a `.lib.ntar`, and installing refuses an `.app.ntar`.
6. Nothing is resolved, fetched or re-verified when an app runs.

**Status today:** not met by either runtime. Two kinds of evidence, kept apart: released neoc 0.3.0, unchanged, runs an unpacked app folder whose native libraries load through `.luaurc` aliases (criterion 4's loading; transcript steps 1, 3 and 11). The admission checks of criteria 1, 3, 5 and 6 are the Python prototype's, not neoc's: its built-in module check compares namespace prefixes (`@neoc/`, `@neocloud/`, ...), not a registry of the modules a runtime provides, and it does not drive NeoCloud, so criterion 2 has no evidence. Jira: [NEOC-767](https://flying-dice.atlassian.net/browse/NEOC-767), [NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768), [NEOC-729](https://flying-dice.atlassian.net/browse/NEOC-729) (epic [NEOC-759](https://flying-dice.atlassian.net/browse/NEOC-759)).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
