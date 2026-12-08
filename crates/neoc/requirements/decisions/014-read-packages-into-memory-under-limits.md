---
type: decision
decided_on: "before 2026-12-02 (inferred from the code)"
---

# Read a package into memory, under limits

A folder, `.zip` or `.tar.gz` that `neoc run` runs is read whole into memory before anything runs, under fixed limits (64 MiB archive, 32 MiB of files, 2,000 entries, 240-character paths). Links and hidden entries (dot-files, `node_modules`, `__MACOSX`) are never read, an unsafe path refuses the whole package, and `require` inside a package sees only the package's files.

## Rationale

A package is often something downloaded, so reading it must be bounded and must never reach outside itself: no unpacking to disk beside it, no links followed, no path that climbs out. A package that cannot see the disk behaves the same wherever it runs, which is what lets NeoCloud share the reader. The cost is that a large folder is refused (see open question 19) and that only Luau files and native libraries are visible to the package.

## Amended by decision 040 (proposed, awaiting the product owner)

A folder, `.zip` or `.tar.gz` is still read into memory under these limits. An `.app.ntar` ([decision 040](040-an-app-ships-as-one-ntar-per-target.md)) is unpacked once to a private folder keyed by its checksum, because native libraries load from files. It stays bounded and confined: no links followed, an unsafe path refuses the whole archive, and `require` sees only the app's files. Its size limits are raised to fit native binaries.

## Related

- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
