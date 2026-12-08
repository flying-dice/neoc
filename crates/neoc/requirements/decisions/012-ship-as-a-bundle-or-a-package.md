---
type: decision
decided_on: 2026-12-02
---

# Ship as one bundle file, as a package, or as an executable

An app or library ships as one bundle file or as a folder, zip or tar.gz of files. `neoc compile` makes a single executable from the app's Luau and its prebuilt native libraries.

## Rationale

Different recipients need different things: one file to paste, a folder to read, an archive to send, a binary to copy. All are the same app.

## Amended by decision 040 (8 December 2026)

An app built for a target ships as one `.app.ntar` ([decision 040](040-an-app-ships-as-one-ntar-per-target.md)), the only form that carries native libraries. **Open, for the product owner:** whether `neoc bundle` (one `.luau` file) and running a folder, zip or tar.gz stay alongside it for pure-Luau apps.

## Related

- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Story: [Ship an app as one bundle file](../stories/014-ship-an-app-as-one-bundle-file.md)
- Story: [Compile an app to one executable](../stories/015-compile-an-app-to-one-executable.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
