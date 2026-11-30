---
type: story
importance: "Should have"
---

# Keep or discard unsaved changes

As a person writing or filling in a form, I want to be warned before I lose typed changes, so that I do not discard work by accident.

## Acceptance criteria

- Cancel on the page editor or the New Project form with nothing changed leaves at once.
- With changes it asks "You have unsaved changes" with Discard Changes and Keep Editing; Keep Editing returns with the text intact.
- Discard Changes leaves the page as it was saved, or closes the form without adding a project.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Projects and project: two columns that collapse to a stack](../decisions/006-two-columns-that-collapse-to-a-stack.md)
