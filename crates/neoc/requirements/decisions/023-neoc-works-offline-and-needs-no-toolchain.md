---
type: decision
decided_on: 2026-12-02
---

# neoc works offline and needs no toolchain; building Rust is the user's job

Decided by the user. `neoc run`, `bundle`, running a zip or tar.gz, `compile` from prebuilt libraries and `init` work offline and need no toolchain. Building a native module is the user's own Rust toolchain's job, with its usual network access (crates.io, git). Only the Rust project kinds depend on that.

Explicit native [GitHub publishing](../stories/041-author-a-package.md) builds with Cargo on the release runners. Sharing and publishing require GitHub access.

## Rationale

neoc stays small and predictable; a toolchain and its network needs belong to the person who chose to write Rust.

## Amended by decision 041 (proposed, awaiting the product owner)

`neoc run`, `compile` and running an `.app.ntar` work offline. `neoc build` ([decision 041](041-an-app-ships-as-one-ntar-per-target.md)) may fetch the native binaries the lock names, and nothing else; it never runs cargo.

## Related

Named installation is an explicit network operation. It resolves source revisions and downloads prebuilt, checksummed native archives without a Rust or Lute toolchain. Subsequent runs and builds consume those project-local files offline. See [story 040](../stories/040-install-a-package-by-name.md).

- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Story: [Start a project of the right kind](../stories/012-start-a-project.md)
- Decision: [neoc is not a Rust toolchain: it never runs cargo](008-never-run-cargo.md)
