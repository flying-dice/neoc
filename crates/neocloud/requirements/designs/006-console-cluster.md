---
type: design
---

# Console: Cluster

## UX mockup

First sketch to settle intent; it is not the prototyped design.

```text
Cluster
 +- node-a  [serving you]   healthy  -+ +- node-c   missing ---------------+
 | heartbeat 2.1 s ago               | | heartbeat 142.0 s ago            |
 | notes   2 VMs 14 MiB idle 3s cache 41ms | No apps loaded.                |
 | hello   2 VMs  9 MiB idle 40s store 120ms | Native modules: [fast_hash missing]
 | Native modules: [fast_hash]       | +----------------------------------+
 +-----------------------------------+
 Port       Adapter                       Limits and security (as configured on node-a)
 cache      postgres                      Call budget 10000 ms    VM heap 64 MiB
 queue      postgres                      VMs per app per node 2  Unload when idle 120 s
 telemetry  postgres, luau:webhook        Secrets: encrypted      Control API: bearer token
 source     github releases, gitlab releases
 Modules apps can require: [platform badges] [library badges]
```

- A node with no heartbeat for 15 seconds is shown as missing; its row is never removed.
- A node missing a native module that other nodes have is flagged in its row (nothing to flag since NEOC-728: no node offers one, [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Run a cluster of identical nodes](../stories/002-run-a-cluster-of-identical-nodes.md)
- Story: [Install native modules on a node](../stories/014-install-native-modules-on-a-node.md)
- Story: [See the cluster](../stories/029-see-the-cluster.md)
- Story: [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
- Decision: [Install native modules by the operator only](../decisions/014-install-native-modules-by-operator-only.md) (superseded by [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md))
