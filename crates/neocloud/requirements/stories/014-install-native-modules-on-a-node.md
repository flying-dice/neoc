---
type: story
importance: "Should have"
---

# Install native modules on a node

> **Superseded in part 2026-12-08** by [Native modules travel only in an app's `.app.ntar`](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md) (NEOC-728, breaking). An operator no longer installs native modules on a node; an app will carry its own in its `.app.ntar` (NEOC-768). The criteria below are what a node does until then; the former criteria are kept under [Superseded criteria](#superseded-criteria).

As an operator, I want a node to say plainly that it loads no native module, so that nothing I set on it runs native code an app was not shipped with.

## Acceptance criteria

- A library on the node's `LUA_CPATH` is not offered as a native module, and a node started with `LUA_CPATH` set says once, as it starts, that the variable is no longer read.
- With `LUA_CPATH` unset the node has no native modules.
- An app loads no library on the node's `LUA_CPATH` by any path (it has no `package.cpath` and no C loader), and a grant of a native module is refused, naming NEOC-768.
- A native library inside an app package (folder, zip, tarball or bundle) is refused.
- The Cluster screen lists no native module on any node, so no node is flagged as missing one.

**Status today:** criteria 1, 2, 3, 4, 5 met (NEOC-728).

Evidence: `spec/neocloud/test_014_native_modules.luau` (one test per criterion), `spec/neocloud/ui/test_029_cluster.py` (5), and the sandbox's `a_nodes_lua_cpath_offers_no_native_module`.

## Notes

See [Native modules travel only in an app's `.app.ntar`](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md), which supersedes [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md). Loading an app's own native modules from its `.app.ntar` is NEOC-768, out of scope here.

## Superseded criteria

Met until 2026-12-08, retired by NEOC-728:

- A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the node starts; one that fails to open or has the wrong ABI is logged and left out.
- With `LUA_CPATH` unset the node has no native modules.
- A native module is granted and declared like any other module; an app without the grant cannot load it by any path.
- A native library inside an app package is refused.
- The Cluster screen lists each node's native modules and flags a node missing one that others have.

## Related

- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
- Design: [Console: Cluster](../designs/006-console-cluster.md)
