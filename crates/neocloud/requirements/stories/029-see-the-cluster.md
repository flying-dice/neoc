---
type: story
importance: "Must have"
---

# See the cluster

As an operator, I want the nodes, loaded apps, ports and limits in one place, so that I can tell whether the cluster is healthy.

## Acceptance criteria

- The Cluster screen lists each node with its last heartbeat, loaded apps and native modules.
- Limits (call time, memory, VMs per app, idle time) and the active adapters are shown.
- Nodes report an empty list of node-installed native modules, including when their host library paths differ. The Cluster screen shows no missing-library warning for that difference.
- A node with no heartbeat for 15 seconds is shown as missing; the node serving the console is marked.

**Status today:** The API checks heartbeats, limits and adapters. The console check starts two nodes, one with a library on its host search path, and verifies that both have empty native-module lists. Each sealed app carries its own native libraries under the operator's grants. [Cluster console check](../../../../spec/neocloud/ui/test_029_cluster.py) · [Sealed-app admission](040-deploy-a-sealed-app.md)

Evidence from the code: (1) each loaded app shows its VMs, memory, idle time and where it loaded from. (2) they are those of the node serving the console, which cluster nodes are expected to share. (4) a retired node's row is never removed.

## Notes

The console polls the nodes every 3 s and the platform view every 15 s.

## Related

- Design: [Console: Cluster](../designs/006-console-cluster.md)
