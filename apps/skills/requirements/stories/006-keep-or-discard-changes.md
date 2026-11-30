---
type: story
importance: "Should have"
---

# Keep or discard unsaved changes

As a person editing a file, I want a warning before I lose typed changes, so that I do not discard work by accident.

## Acceptance criteria

- Cancel, or Escape, with nothing changed leaves the editor at once.
- With changes it asks Discard Changes or Keep Editing; Keep Editing returns to the editor with the text intact.
- Discard Changes leaves the file as it was saved.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
- Decision: [Save explicitly](../decisions/003-save-explicitly.md)
