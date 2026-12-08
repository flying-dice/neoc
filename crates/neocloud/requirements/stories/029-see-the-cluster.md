---
type: story
importance: "Must have"
---

# See the cluster

As an operator, I want the nodes, loaded apps, ports and limits in one place, so that I can tell whether the cluster is healthy.

## Acceptance criteria

- The Cluster screen lists each node with its last heartbeat, loaded apps and native modules.
- Limits (call time, memory, VMs per app, idle time) and the active adapters are shown.
- A node missing a native module the others have is flagged.
- A node with no heartbeat for 15 seconds is shown as missing; the node serving the console is marked.

**Status today:** criteria 1, 2, 3, 4 met. Since NEOC-728 no node offers a native module ([decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)), so every node's list is empty and criterion 3 has nothing to flag until apps carry their own in an `.app.ntar` (NEOC-768).

Evidence from the code: (1) each loaded app shows its VMs, memory, idle time and where it loaded from. (2) they are those of the node serving the console, which cluster nodes are expected to share. (4) a retired node's row is never removed.

## Notes

The console polls the nodes every 3 s and the platform view every 15 s.

## Related

- Design: [Console: Cluster](../designs/006-console-cluster.md)
