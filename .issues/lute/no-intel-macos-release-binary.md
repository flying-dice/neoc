# No Intel macOS release binary

- **What:** Lute v1.0.0's release publishes binaries for Linux, macOS arm64 and Windows, and none for Intel macOS (`x86_64`). Seen in the v1.0.0 release assets, the ones `scripts/lute.sh` pins.
- **See it:** the assets of the Lute v1.0.0 release on GitHub: no `lute-macos-x86_64.zip`. `scripts/lute.sh` on an Intel Mac has nothing to fetch.
- **neoc:** the repository's tooling runs on the pinned Lute, so neoc drops Intel Mac support rather than keep a shell exception for it: [decision 039](../../crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md).
- **Found:** 2026-12-08, deciding where the release's last shell tooling (`scripts/stamp-version.sh`) had to stay.
