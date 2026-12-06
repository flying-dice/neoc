---
type: story
importance: "Must have"
---

# Hold a release that asks for more modules

As an operator, I want a release that declares modules beyond the grants to wait for me, so that an update cannot widen an app's power.

## Acceptance criteria

- A release declaring the granted modules or fewer deploys as usual.
- A release declaring more is shown as needing approval, with the extra modules listed, and is not deployed, even with auto-deploy on.
- The live version keeps running while a release is held.
- Accepting makes the app's grants exactly the modules that release declares and deploys it; nothing in a release grants itself.
- Approval can be given from the Releases page, the API or MCP.
- Only the newest held release waits: an older held release is superseded, though a person can still deploy it by hand.
- After a revoke, deploying the live release again from the catalog holds it again; a direct deploy is not held and leaves the module pending.

**Status today:** all seven criteria met. When a newer release is held, an older held one becomes `superseded` (a status the Releases page shows with a note); deploying it by hand holds it again, and accepting it makes it live (`spec/neocloud/test_018_019_held_and_source.py`).

Evidence from the code: (1) the grants stay as they were when it declares fewer. (2) deploying it by hand, from MCP or after a revoke does not get around the hold. (4) the README now says accepting sets the grants to exactly the modules the release declares: a module the app was granted and the release no longer declares is revoked (see Open Questions).

## Notes

From the code: a release is held when it declares modules the app's grants do not cover, whatever the live version declared. A held release is stored as a revision (it can be previewed) and its status is `needs-approval`; accepting it reuses that revision with no new download. When a newer release is held, an older held one is marked `superseded` (the newest held one is `needs-approval`); a release within the grants that goes live leaves an older held one as it was. The user's decision is that only the newest held release waits ([Hold only the newest release](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)).

A direct deploy (CLI, API, MCP, console editor) is never held: it goes live with the modules still pending ([Decide on modules when I deploy directly](013-decide-on-modules-when-i-deploy-directly.md)).

## Related

- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Hold only the newest release](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)
