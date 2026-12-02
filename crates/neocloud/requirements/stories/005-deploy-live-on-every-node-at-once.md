---
type: story
importance: "Must have"
---

# Deploy live on every node at once

As an app developer, I want a deploy to take effect everywhere in moments, so that I see my change without waiting or restarting anything.

## Acceptance criteria

- After a deploy, the next request on any node is answered by the new revision within 1 second.
- A request already running when the deploy lands finishes on the old revision.
- A deploy that fails to load leaves the live revision serving.
- A node that has never served the app loads it on its first request and unloads it after 120 seconds idle (configurable).

**Status today:** criteria 2, 4 met; criterion 1 partly met (typically milliseconds (`poc.ts` measures it); up to the 5 s refresh if an announcement is missed); criterion 3 not met (the deploy is accepted without being loaded; a node that then fails to build the new revision answers 502 for that app until a deploy or rollback fixes it, although its log says it is still serving the old one (see Open Questions)).

## Notes

From the code:

- A load runs the app's entry module once per VM, under the call budget, and builds 2 VMs per app per node by default. A load failure (an entry that raises, a module the app is not granted, a native module not installed on this node) is written to the app's log as `<revision> failed to load: …`.
- A cluster-wide deploy is not reported as partly failed: the deploy call answers success once the revision is stored and active, and each node loads it on its own. This answers the former question about a node that cannot load.
- A deploy, rollback, secret change or grant change rebuilds the pool of every node that has the app loaded; requests in flight finish on the old pool.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
