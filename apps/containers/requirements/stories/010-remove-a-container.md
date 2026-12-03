---
type: story
importance: "Must have"
---

# Remove a container

As a person tidying up, I want to remove a container, so that it stops using space and names.

## Acceptance criteria

- Remove… opens a sheet with Remove While Running and Remove Anonymous Volumes, both off.
- For a stack member the sheet says Compose makes the container again the next time the stack starts.
- A running container is refused without Remove While Running, and the refusal says why in a banner.
- On success the container disappears from the list and the inspector closes.
- A container that is already gone says so instead of failing silently.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
