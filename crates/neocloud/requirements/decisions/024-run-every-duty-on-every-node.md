---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Run every duty on every node

Every node runs the same background duties: deploy announcements, a refresh poll, queue delivery, cron, expiry sweeps, release polling and the heartbeat. The shared database decides who does each piece of work, so there is no leader and no singleton to fail over.

## Rationale

Nodes can be added or lost at any time, which is what makes a cluster the same binary pointed at one database.

## Related

- Story: [Run a cluster of identical nodes](../stories/002-run-a-cluster-of-identical-nodes.md)
- Story: [Run work on a schedule](../stories/024-run-work-on-a-schedule.md)
