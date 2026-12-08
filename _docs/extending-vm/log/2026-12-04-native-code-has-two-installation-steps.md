# 2026-12-04 · A source split and a runtime cutover are separate events

The 16 vendor crates moved to individual GitHub repositories. neoc pins their source revisions and still registers the existing `vnd:*` imports. An app using `vnd:toml` should keep that name while that registration ships. A bare name in a `neoc init --kind rust-lib` example describes an independently loaded native module. The release design calls for compatibility, ABI and target checks before a vendor module changes how it loads. [Vendor migration status](../../../crates/neoc/requirements/designs/007-vendored-native-plugins.md)

For any native extension already distributed this way, publishing a binary and granting an app access do different jobs. The operator must install a matching artifact on each serving node. A grant recorded by the cluster cannot supply a missing local file. [NeoCloud operator contract](../../../crates/neocloud/requirements/stories/014-install-native-modules-on-a-node.md)

Superseded on 2026-12-06: [the vendor modules left neoc and NeoCloud](2026-12-06-vendor-modules-left-neoc.md).
Superseded on 2026-12-08 for NeoCloud: [the bare-name lookup is retired](../../native-modules/log/2026-12-08-the-bare-name-lookup-is-retired.md), and a node installs no native module until the `.app.ntar`.
