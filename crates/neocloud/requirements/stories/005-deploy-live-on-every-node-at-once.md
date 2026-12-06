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

**Status today:** all four criteria met; criterion 1 is typically milliseconds (`spec/neocloud/test_005_hot_deploy.py` measures it), up to the 5 s refresh if an announcement is missed. Criterion 3: a node that fails to build the new revision keeps serving the old pool, answers requests with it, and writes `<revision> failed to load: still serving <old revision>` to the app's log; the build is not retried until the next announcement (`spec/neocloud/test_005_hot_deploy.py`: deploy a good revision, then one that raises at load).

## Notes

From the code:

- A load runs the app's entry module once per VM, under the call budget, and builds 2 VMs per app per node by default. A load failure (an entry that raises, a module the app is not granted, a native module not installed on this node) is written to the app's log as `<revision> failed to load: …`.
- A node that has never loaded the app has nothing to keep serving: a first revision that fails to load answers 502 on every node and says why in the app's log (`<revision> failed to load: …`); the next good deploy serves at once (`test_005_hot_deploy.py`). Falling back to the last revision that loaded is open to the user's decision ([open question 3](../index.md#open-questions)).
- A cluster-wide deploy is not reported as partly failed: the deploy call answers success once the revision is stored and active, and each node loads it on its own. This answers the former question about a node that cannot load.
- A deploy, rollback, secret change or grant change rebuilds the pool of every node that has the app loaded; requests in flight finish on the old pool.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
