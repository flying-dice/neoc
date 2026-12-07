---
type: story
importance: "Must have"
---

# Roll back to an earlier revision

As an operator, I want to make an earlier revision live again, so that I can undo a bad deploy quickly.

## Acceptance criteria

- `neocloud rollback <app> <revision>` makes that revision live on every node within 1 second.
- Rolling back does not download or rebuild anything.
- A rollback to a revision that needs a module the app is no longer granted is held for approval like a release: the live version keeps running until a person accepts it.
- The log records who or what rolled back and to which revision.

**Status today:** all four criteria met. A rollback to a revision whose declared or required modules the app is no longer granted is held (`held: true`, with the modules in `extra`), logged as waiting for approval, and listed as held on the Deployments page with an *Accept and roll back* action; accepting (API `accept: true`, `neocloud rollback --accept`, MCP `rollback_app` with `accept`) grants those modules and rolls back, and any later deploy or rollback drops the held one. The log records who rolled back (`console`, `cli` or `mcp`) and to which revision (`spec/neocloud/test_007_rollback.py`).

Evidence from the code: (1) the full revision id is needed; an unknown one answers `no such revision`. (2) no new revision is made and nothing is fetched from a release host; each node that has the app loaded rebuilds its VMs from the stored bundle.

## Notes

Rolling back checks the app’s module grants. A module is named as it loads: a revision that requires `@NEOC/time` needs `@neoc/time`, as Luau takes the scope in any case, so it is held like one that requires `@neoc/time`. Resource access resolves when the app imports or uses a resource, and rolling back preserves its data. Accepting adds the modules the revision needs; it does not remove any (unlike accepting a release, which sets the grants to exactly what the release declares).

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Hold a rollback that needs a revoked module](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)
