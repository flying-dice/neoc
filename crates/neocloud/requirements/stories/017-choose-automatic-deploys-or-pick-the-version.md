---
type: story
importance: "Must have"
---

# Choose automatic deploys or pick the version

As an operator, I want an auto-deploy switch per app, so that I decide whether new releases go live by themselves.

## Acceptance criteria

- With auto-deploy on, the newest release goes live once synced and newer prereleases become previews.
- With it off, nothing goes live by itself and the project card and Releases page show that a newer version exists.
- A release built before goes live again without a download.
- A failed release leaves the live one running and shows its reason.
- A GitLab upcoming release or a semver prerelease tag counts as a prerelease.
- With auto-deploy off, every release offers Deploy and Preview so a person picks the version.

**Status today:** criteria 1, 2, 3, 4, 5, 6 met.

Evidence from the code: (1) previews can be turned off with Preview prereleases.

## Related

- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
