---
type: decision
decided_on: 2026-12-02
---

# Hold releases that ask for more modules

Catalog installs ask the person to accept the modules. A release declaring modules beyond the grants is held until accepted, even with auto-deploy on, while the live version keeps running. Only the newest held release waits, and a rollback that needs a revoked module is held the same way ([Hold only the newest release](036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)). Accepting makes the grants exactly what the release declares.

## Rationale

An update must not widen an app's power unseen, and holding is safer than failing.

## Related

- Story: [Hold a release that asks for more modules](../stories/018-hold-a-release-that-asks-for-more-modules.md)
- Story: [Choose automatic deploys or pick the version](../stories/017-choose-automatic-deploys-or-pick-the-version.md)
- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
