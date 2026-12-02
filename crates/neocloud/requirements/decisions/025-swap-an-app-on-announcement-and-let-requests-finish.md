---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Swap an app when a change is announced, and let running requests finish

A deploy, rollback, secret or grant change is announced to every node; a node that has the app loaded builds the new VMs in the background and swaps them in, and requests already running finish on the old ones. A node that has not loaded the app does nothing until its first request, and a node re-reads every active revision every 5 seconds in case an announcement was missed.

## Rationale

A change is live in moments without dropping a request and without a restart.

## Related

- Story: [Deploy live on every node at once](../stories/005-deploy-live-on-every-node-at-once.md)
