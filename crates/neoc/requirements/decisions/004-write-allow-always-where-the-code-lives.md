---
type: decision
decided_on: 2026-12-02
---

# Write allow always where the code lives

Allow always writes `"allow"` in `neoc.json`, so the next run needs no prompt. For a script that is the `neoc.json` found by walking up from the current directory; for a directory package it is the package's own `neoc.json`; for an archive it is a per-user trust store keyed by the archive's content, so a changed archive asks again.

## Rationale

A file next to the code is visible, reviewable and shareable with a team. An archive cannot be modified, so the answer lives with the person, and keying by content means an archive that changes is not silently trusted.

## Related

- Story: [Remember allowed modules in neoc.json](../stories/005-remember-allowed-modules-in-config.md)
- Story: [Remember answers for an archive I cannot modify](../stories/006-remember-answers-for-archives.md)
- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Design: [neoc.json and the per-user trust store](../designs/002-neoc-json-and-trust-store.md)
