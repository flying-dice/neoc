---
type: decision
decided_on: 2026-12-08
---

# Intel Macs are not supported

Decided by the user, 8 December 2026: "Drop support for Intel Macs". v0.3.0 shipped `neoc-x86_64-apple-darwin` (built on `macos-15-intel`); the next release does not.

## Why

- Lute v1.0.0 publishes no Intel macOS binary ([`.issues/lute/no-intel-macos-release-binary.md`](../../../../.issues/lute/no-intel-macos-release-binary.md)). The repository's tooling runs on the pinned Lute (`scripts/lute.sh`, [story 030](../stories/030-run-my-lute-project-unchanged.md), "Repository tooling is Luau"), so an Intel Mac cannot run the tooling, and neoc cannot be compared with its reference there.
- The Intel macOS release runner was the one place the tooling had to stay shell: `scripts/stamp-version.sh`, which the release ran on every target. With no Intel target it is Luau like the rest (`scripts/stamp-version.luau`).

## What changes

- Supported platforms: Linux x86-64 and arm64 (glibc 2.35 or later), macOS arm64, and Windows x86-64 for `neoc`.
- A release publishes no `neoc-x86_64-apple-darwin` or `neocloud-x86_64-apple-darwin`. `native-module-ci.yml` and `native-module-release.yml` build and check macOS arm64 only, and a module's release archives carry no `x86_64-apple-darwin` target.
- `scripts/install.sh` on an Intel Mac refuses, saying it is not supported, rather than asking for an asset that does not exist. An x86_64 shell under Rosetta on an Apple silicon Mac is still installed as arm64.
- v0.3.0's Intel macOS assets stay on its release; nothing is removed.

## Related

- Story: [Test a native module with a released neoc](../stories/028-test-a-native-module-with-a-released-neoc.md)
- Story: [Develop a native module at one neoc version](../stories/029-develop-a-native-module-at-one-neoc-version.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
- Design: [Vendored native plugins](../designs/007-vendored-native-plugins.md)
- Decision: [Lute is neoc's reference](026-lute-is-neocs-reference.md)
