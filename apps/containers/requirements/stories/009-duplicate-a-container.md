---
type: story
importance: "Should have"
---

# Duplicate a container

As a person who needs a second copy, I want to duplicate a container’s setup, so that I do not retype it.

## Acceptance criteria

- Duplicate opens the form filled from the container with a free name: `web-copy`, then `web-copy-2`, `web-copy-3`.
- Host ports are cleared, so the copy does not clash with the original.
- The form is ready to submit when the filled values are valid; the original is left alone.
- Start Now is off, and the form’s footer says the copy shares the original’s named volumes and folders, so nothing runs against the same data until the person chooses.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Edit recreates the container, and says what that costs](../decisions/003-edit-recreates-and-warns.md)
