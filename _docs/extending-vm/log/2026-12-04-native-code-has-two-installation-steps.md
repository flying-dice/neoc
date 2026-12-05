# 2026-12-04 · A source split and a runtime cutover are separate events

The 16 vendor crates moved to individual GitHub repositories. neoc pins their source revisions and still registers the existing `vnd:*` imports. An app using `vnd:toml` should keep that name while that registration ships. A bare name in a `neoc init --kind rust-lib` example describes an independently loaded native module. The release design calls for compatibility, ABI and target checks before a vendor module changes how it loads. [Vendor migration status](../../../crates/neoc/requirements/designs/007-vendored-native-plugins.md)

**2026-12-05:** The move was undone. The vendor crates are ordinary directories in neoc's tree again, and neoc no longer pins the `neoc-vnd-*` repositories. Moving a module to native loading is still a separate step. [Design 007](../../../crates/neoc/requirements/designs/007-vendored-native-plugins.md#source-location)

For any native extension already distributed this way, publishing a binary and granting an app access do different jobs. The operator must install a matching artifact on each serving node. A grant recorded by the cluster cannot supply a missing local file. [NeoCloud operator contract](../../../crates/neocloud/requirements/stories/014-install-native-modules-on-a-node.md)
