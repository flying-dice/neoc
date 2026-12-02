---
type: story
importance: "Should have"
---

# Install native modules on a node

As an operator, I want to make a native library available to apps, so that apps can use fast native code without it running unchecked.

## Acceptance criteria

- A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the node starts; one that fails to open or has the wrong ABI is logged and left out.
- With `LUA_CPATH` unset the node has no native modules.
- A native module is granted and declared like any other module; an app without the grant cannot load it by any path.
- A native library inside an app package is refused.
- The Cluster screen lists each node's native modules and flags a node missing one that others have.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (3) a grant for one this node lacks is refused.

## Notes

See [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md).

See [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md).

From the code: a grant is refused only when the node that receives it lacks the module; the other nodes are not asked. An app granted a module a node lacks fails to load on that node, with a log line naming the module and the node ([Native modules on every node](../index.md#contradictions-between-decisions-readme-and-code)).

## Related

- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
- Design: [Console: Cluster](../designs/006-console-cluster.md)
