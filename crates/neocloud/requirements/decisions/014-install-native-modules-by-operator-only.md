---
type: decision
decided_on: 2026-12-02
---

# Install native modules by the operator only

> **Superseded 2026-12-08** by [Native modules travel only in an app's `.app.ntar`](040-native-modules-travel-only-in-an-apps-ntar.md) (NEOC-728). A node no longer installs native modules from its `LUA_CPATH`. Kept as a record.

A node's native modules come from its `LUA_CPATH` and are installed by the operator. They are never shipped inside an app and must be granted to each app. Every node needs them.

## Rationale

Native code runs outside the sandbox with the process's full power, so only the person who runs the node may add it.

## Related

- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
- Design: [Console: Cluster](../designs/006-console-cluster.md)
