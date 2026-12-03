---
type: story
importance: "Must have"
---

# Run a cluster of identical nodes

As a platform engineer, I want to point several nodes at one shared Postgres, so that apps stay available when a node is added, lost or restarted.

## Acceptance criteria

- Nodes started from the same binary and the same database serve any app through any load balancer with no session affinity.
- A deploy made through one node is served by every node within 1 second.
- Stopping one node loses no request to the others and loses no queued message or cron occurrence.
- A cron occurrence runs once across the cluster, not once per node.
- A node that stops heartbeating is shown as lost on the Cluster screen within 30 seconds.

**Status today:** criteria 1, 2, 4, 5 met (criterion 2: typically milliseconds, `poc.ts` and `test_005_hot_deploy.py` measure it; if the announcement is missed, a node catches up at its next refresh, within 5 s by default); criterion 3 partly met (the compose load balancer retries on another node and a message held by a dead node is delivered again after 30 s; a cron occurrence the dead node had already claimed is not run again, which waits on [open question 5](../index.md#open-questions)).

Evidence from the code: (5) it shows as missing after 15 s without a heartbeat (the heartbeat is every 5 s); the row is never removed, so a retired node stays listed as missing.

## Notes

From the code:

- Every node runs every background duty (deploy announcements, a refresh poll, queue delivery, cron, expiry sweeps, release polling, heartbeat); the shared database decides who does each piece of work, so there is no leader to lose ([Run every duty on every node](../decisions/024-run-every-duty-on-every-node.md)).
- Node names must be unique; a node started with a name already in use takes over that row.

## Related

- Design: [Console: Cluster](../designs/006-console-cluster.md)
- Decision: [Run every duty on every node](../decisions/024-run-every-duty-on-every-node.md)
