---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Keep every revision, named by its content

A revision's id is the first 16 digits of a digest of its content, so the same bundle deployed twice is one revision. Revisions are kept for ever, and any of them can be previewed or made live again.

## Rationale

Rollback and preview need no rebuild, and a node's cached copy of a revision can never be stale.

## Related

- Story: [Preview a revision before it is live](../stories/006-preview-a-revision-before-it-is-live.md)
- Story: [Roll back to an earlier revision](../stories/007-roll-back-to-an-earlier-revision.md)
