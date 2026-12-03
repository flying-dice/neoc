---
type: decision
decided_on: 2026-12-02
---

# Deny every module by default (zero trust)

An app can `require` no module, not even HTTP or JSON; it is pure Luau. It declares modules in `apis` as a request, and a person grants them per module (the code lets a granted module be used even if it is not declared). Values the platform hands the app need no grant ([Hand platform values to apps without a grant](034-hand-platform-values-to-apps-without-a-grant.md)); before the first release there is no migration to specify ([Owe no migration](035-owe-no-migration-before-the-first-release.md)). There is no group grant.

## Rationale

A mistake or a hostile app reaches nothing it was not given, and declaring plus granting makes the need visible.

## Related

- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
