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

**Status today:** not met in neoc. The proof of concept meets 1, 3, 4, 5 and 6 for `neoc run` on released neoc 0.3.0 (steps 3, 4 and 7); 2 is its label check only. Jira: [NEOC-754](https://flying-dice.atlassian.net/browse/NEOC-754), [NEOC-729](https://flying-dice.atlassian.net/browse/NEOC-729).

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/040-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
