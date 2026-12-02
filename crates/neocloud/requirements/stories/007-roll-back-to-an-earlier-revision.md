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

**Status today:** criteria 1, 2 met; criterion 4 partly met (it records `rolled back to <revision>` but not who; grants record who granted, rollbacks do not); criterion 3 not met (decided by the user on 2026-12-02; today the rollback is not held: it goes live, the app fails to load with `<module> isn't granted to <app>` and requests answer 502).

Evidence from the code: (1) the full revision id is needed; an unknown one answers `no such revision`. (2) no new revision is made and nothing is fetched from a release host; each node that has the app loaded rebuilds its VMs from the stored bundle.

## Notes

Rolling back does not check the app's bindings or grants, and data is untouched.

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Hold a rollback that needs a revoked module](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)
