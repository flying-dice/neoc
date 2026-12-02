---
type: decision
decided_on: 2026-12-02
---

# A package's own allow list is a request the person confirms

Decided by the user. The `allow` list in the `neoc.json` of a folder, `.zip` or `.tar.gz` run with `neoc run` is a request, not a grant. On the first run neoc asks once, listing all the requested modules; the answer is stored in the trust store (for an archive keyed by its content, so a changed archive asks again). Flags and `-A` still grant as usual.

## Rationale

Zero trust means the person, not the author of what they downloaded, decides what a run may use. One prompt listing the modules keeps it quick.

## Related

- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Story: [Remember answers for an archive I cannot modify](../stories/006-remember-answers-for-archives.md)
- Decision: [Deny modules by default, per module](002-deny-modules-by-default.md)
