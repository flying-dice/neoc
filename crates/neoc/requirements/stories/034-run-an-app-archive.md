---
type: story
importance: "Must have"
---

# Run an app archive

As an app developer or operator, I want an app that cannot run here to be refused with a plain message before any of it runs, the same way by `neoc run` and by NeoCloud.

## Acceptance criteria

1. `neoc run <file>.app.ntar[.gz]` reads `ntar.json` and refuses, before anything runs, an app built for another target (`this is a macos_arm64 app; this machine is linux_x64`), for another native ABI, or that requires a built-in module this runtime does not provide (`this app needs @neocloud/http (used by app), which this runtime does not provide: `@neocloud/*` modules are `NeoCloud`'s platform modules`).
2. NeoCloud makes the same check from the same code.
3. The first run asks once for the grants `ntar.json` requests and remembers the answer for the archive's checksum (decision 019); a compressed copy of the same archive does not ask again; flags and `-A` grant as usual.
4. The archive is unpacked once to a folder keyed by its checksum, and its native libraries load from there through their aliases (decision 014 as amended).
5. `neoc run` refuses a `.lib.ntar`, and installing refuses an `.app.ntar`.
6. Nothing is resolved, fetched or re-verified when an app runs.

**Status today (8 December 2026):** met by `neoc run` for everything but criterion 2 and the installing half of criterion 5 ([`crates/neoc/src/ntar.rs`](../../src/ntar.rs), checked by [`tests/ntar.rs`](../../tests/ntar.rs) and [`features/034-run-an-app-archive.feature`](../../features/034-run-an-app-archive.feature) on Linux x86-64 and Windows x64, and by the real-input runs described in story 033).

- 1: met. `neoc run <file>.app.ntar[.gz]` reads and checks the archive and asks the shared `neoc_package::ntar::Host` before any code runs, with the messages of design 009 for another target, another ABI and a built-in only NeoCloud provides. The host is built with an exact catalog of this runtime's own inventory (`Host::with_catalog`): every `@neoc/*` and `@lute/*` module it links, and the `@std/*` modules that exist in the embedded Lute library, so a module that does not exist (`@neoc/typo`, `@std/typo`) is refused by name (`which no runtime provides`) before any app code runs.
- 2: **not met.** NeoCloud does not yet call `Host::neocloud(..).admit(&App)`.
- 3: met. The request is confirmed once at a terminal (`once` records nothing; `always` is kept in the trust store under the tar's digest), a compressed copy is the same app, and `--allow`, `NEOC_ALLOW` and `-A` grant as usual. A `neoc.json` in the working directory is not read and grants nothing. Without a terminal the run is refused with the list and the flag.
- 4: met. The app is unpacked once to `$XDG_CACHE_HOME/neoc/apps/<digest>` (`~/.cache/neoc/apps/<digest>`), and its libraries load from there through the aliases of its own `.luaurc`. Its Luau and configuration files come from the archive, so nothing in the working directory, the folder above the cache or the source it was built from is read.
- The loader opens only the regular files this run extracted for the app, each as `ntar.json` hashes it. `package.loadlib` of any other path (a library of the machine, a climb, a link) finds nothing, even with every grant given; the grants stay a separate question that the policy asks first.
- 5: `neoc run` refuses a `.lib.ntar`. **Not met:** installing refuses an `.app.ntar` (neoc has no install command; `neoc_package::ntar::require_lib` is the check it would use).
- 6: partly. Nothing is resolved or fetched, and a library is not checked against a checksum, but each run reads the whole archive and checks every file against `ntar.json` before it admits the app; reading is bounded by the package limits.

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
