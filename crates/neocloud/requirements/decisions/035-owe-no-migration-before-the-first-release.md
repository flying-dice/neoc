---
type: decision
decided_on: 2026-12-02
---

# Owe no migration before the first release

Decided by the user ("It's all prerelease, don't worry"). Until the first release there are no backward-compatibility or migration obligations. The one-off migration that granted existing apps the modules their code required is not a precedent and is not specified as a requirement.

## Rationale

Nothing is deployed that needs protecting, so requirements describe the intended product and may change stored shapes freely.

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
