---
type: story
importance: "Must have"
---

# Author a package

As a package author, I want to scaffold a Luau or Rust/Cargo package, share its source and publish a version with the neoc GitHub commands, so that somebody else can install it by name.

## Acceptance criteria

- `neoc init` can scaffold a usable Luau project or a native Cargo project. The Git source archive keeps runtime dependencies and omits the scaffold’s development aliases and editor-only dependency. Existing project kind flags remain valid.
- The GitHub command group exposes a way to share a project and a way to publish a version. Authors can discover both commands before authenticating.
- An author can use the same publish flow to release tagged Luau source or a native package with the required target artifacts. Native compilation uses `cargo build --release`. The release flow handles the Git and GitHub operations. A clean project can install the released version by name.
- Sharing pushes the current clean, committed branch without force. The author chooses an existing GitHub repository or explicitly chooses public or private visibility for a new one. Sharing never stages files, creates commits or changes an existing origin.
- Publishing takes the package manifest version without a leading `v`, pushes an immutable `v<version>` tag at the shared HEAD and reports success only for a published release. A retry accepts the same revision and a different revision is refused. When a draft already occupies a version, publication preserves its contents and asks its owner to inspect it. Git and the authenticated GitHub CLI provide credentials.
- A native release uses the tag workflow from a released neoc to compile, inspect and load the library on Linux x64, Linux arm64 and macOS arm64. Each asset pair contains a checked archive and checksum. Both the bare Cargo starter and the public module kit template use the workflow.

## Author workflow

Publishing a SemVer prerelease such as `0.2.0-beta.1` marks the GitHub Release as a prerelease, so consumers can select its exact tag while the latest stable release remains discoverable. A retry refuses a release whose prerelease flag disagrees with the tag and preserves its existing metadata.

Before pushing a new native prerelease tag, the CLI checks the committed release workflow. An official neoc publisher pinned to v0.3.3 or earlier creates stable releases for all tags, so publication stops and asks the author to update that pin. An already published, correctly marked prerelease remains verifiable.

If neoc was built from a source export without its Git revision or release tag, creating a standalone native package fails before writing files. The diagnostic explains how to build neoc with the source commit so the SDK and release workflow can use the same revision.

Before pushing a tag, publication checks whether the author already has a draft for that version. A refused publish leaves the Git refs and the draft intact. The author can retry after resolving the draft. A successful native workflow still requires intact checksums for the three published archives. When the release carries a health record, it must match the repository, tagged commit and packages. Older workflows that produced no health record need their successful tag run as evidence.

A native retry can verify an already published release after GitHub removes its Actions run history. It checks the release health record against the shared commit, repository, tag and target set, and each published archive digest against the corresponding checksum. Missing or inconsistent evidence fails the retry.

The v0.3.3 workflow also published an Intel macOS archive. When that pair is present, a retry verifies it alongside the three current targets.

A release's schema-1 health record identifies its own neoc version and native ABI. The publisher checks those fields against the workflow's version and ABI format; the author can verify an older release with a newer neoc.

At the root of the initialized project, review and commit the source with Git. Run `neoc github share --repo OWNER/REPO` (add `--create public` for a new repository that supports named installation, or `--create private` for private sharing), then `neoc github publish 0.1.0`. Once shared, the GitHub origin identifies the repository. Set the version in the Luau package's Loom manifest or native crate's Cargo manifest before committing. A native package commits its Cargo.lock, declarations and tag-triggered release workflow. A release scaffold pins the SDK, runtime and workflow to its release tag. A development scaffold pins them to the same Git revision, which must be available on GitHub before distribution. The release runners build the matching development runtime when prebuilt release binaries are unavailable. The public kit template also supplies reusable benchmarks and module specs.

## Verification

The author scenarios drive a local bare Git repository and GitHub command stand-in. The native scenario builds the tagged Cargo source and exercises packaging and grants on the host. Windows verified the command help and generated files. Candidate `c44d4f64` also shared both fresh scaffolds to public repositories and published and retried their v0.1.0 releases. The hosted workflow checked native loading and grants on Linux x64, Linux ARM64 and macOS ARM64. Fresh consumers installed every target, and both package kinds returned the expected greeting on Linux x64. [Public releases, run and digests](../../../../_docs/packages/log/2026-12-10-public-package-release-qualification.md)

## Related

- [neoc init flow](../designs/003-neoc-init.md)
- [Native module contract](../designs/004-native-module-contract.md)
- [Publish a native package](035-publish-a-native-package.md)
