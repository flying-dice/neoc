---
type: decision
decided_on: 2026-12-02
---

# Hold only the newest release, and hold a rollback that needs a revoked module

Decided by the user. Only the newest held release waits for approval: an older held release is superseded, and can still be deployed by hand. A rollback to a revision that needs a module the app has since lost is held for approval like a release, and the live version keeps running.

## Rationale

A person sees one pending decision per app, and neither an update nor an undo can widen or break an app unseen. The code does both: an older held release becomes `superseded`, and a held rollback leaves the live revision serving until it is accepted.

## Related

- Story: [Hold a release that asks for more modules](../stories/018-hold-a-release-that-asks-for-more-modules.md)
- Story: [Roll back to an earlier revision](../stories/007-roll-back-to-an-earlier-revision.md)
- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
