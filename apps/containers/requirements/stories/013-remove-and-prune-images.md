---
type: story
importance: "Should have"
---

# Remove and prune images

As a person reclaiming space, I want to remove an image, or all the dangling ones, so that disk space comes back.

## Acceptance criteria

- Remove… on an image opens a sheet with a Force switch.
- An image a running container uses is never removed, even with Force; the sheet says so.
- An image used only by stopped containers needs Force.
- Remove Dangling Images… asks first, says how many images and about how much space, and afterwards reports “Freed 410 MB”.
- Images with a name or with a container are never pruned.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
