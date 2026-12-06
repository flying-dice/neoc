# Requesting and approving app capabilities

List the modules your app imports in the `apis` array of `neocloud.json`. An operator grants them on the app’s **Environment** page. For a direct CLI deploy, `--grant-declared` is an explicit approval of the list. Local `neocloud dev` grants the declared modules automatically, so a successful dev run can still leave a production deployment needing approval.

A declaration requests a capability. The current runtime checks the **app’s grant** at import time. A declared module can be pending, and a previously granted module can still load after it is omitted from a manifest. Review the effective grants in Environment when removing a dependency.

For a catalog release that requests additional modules, the live revision stays active while the release awaits approval. Accepting the release sets the grants to **exactly its declared set**. Review removals as well as additions before accepting. Access to another app’s resource has its own sharing rules. [Resource URI guide](../require-uri/neocloud.md)

Lute's native modules are linked into every node, but none of them is among the modules an app can be granted. That covers every `@lute/*` name: `@lute/process`, `@lute/system`, `@lute/fs`, `@lute/io`, `@lute/time`, `@lute/task`, `@lute/crypto`, `@lute/net` (with `@lute/net/client` and `@lute/net/server`), `@lute/vm` and `@lute/luau`. An app cannot load them, so it cannot end the node with `process.exit`, open a listener or an outbound connection with `@lute/net`, or test for files on the node's disk with `@lute/luau`. Lute libraries that need them, such as `@std/path` and `@std/net`, fail to load in an app.

[Journal: what @lute/net, @lute/vm and @lute/luau trust](log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: Lute's library needs native grants](log/2026-12-06-lutes-library-needs-native-grants.md) · [Journal: who approves a new dependency](log/2026-12-04-who-approves-a-new-dependency.md) · [Grant and release behavior](../../crates/neocloud/README.md#zero-trust-modules-an-app-may-use)
