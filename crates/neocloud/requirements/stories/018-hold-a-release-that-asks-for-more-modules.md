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

**Status today:** criteria 1, 2, 3, 4, 5, 7 met; criterion 6 not met (decided by the user on 2026-12-02; today an older held release stays `needs-approval` beside the newer one).

Evidence from the code: (1) the grants stay as they were when it declares fewer. (2) deploying it by hand, from MCP or after a revoke does not get around the hold. (4) corrects the README's "accepting grants the new modules": a module the app was granted and the release no longer declares is revoked (see Open Questions).

## Notes

From the code: a release is held when it declares modules the app's grants do not cover, whatever the live version declared. A held release is stored as a revision (it can be previewed) and its status is `needs-approval`; accepting it reuses that revision with no new download. Today a held release stays `needs-approval` when a newer release arrives: auto-deploy considers the newest stable release, so 1.4 within the grants goes live while 1.3 stays listed as held. The user's decision is that only the newest held release waits ([Hold only the newest release](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)).

A direct deploy (CLI, API, MCP, console editor) is never held: it goes live with the modules still pending ([Decide on modules when I deploy directly](013-decide-on-modules-when-i-deploy-directly.md)).

## Related

- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Hold only the newest release](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)
