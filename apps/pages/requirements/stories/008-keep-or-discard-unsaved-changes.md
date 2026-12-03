---
type: story
importance: "Should have"
---

# Keep or discard unsaved changes

As a person using VOS, I want to be asked before I lose what I typed, so that Cancel or Escape does not throw away work by accident.

## Acceptance criteria

- Cancel or Escape on a form with no difference from its start closes it at once.
- With a difference, a choice appears: "You have unsaved changes." with Discard Changes in red; Keep Editing, an outside click or Escape keeps the form.
- At a regular width the choice is a popover under Cancel with no Cancel button; on a narrow screen it is an action sheet with Keep Editing.
- Putting every field back to its start counts as no difference.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Field errors sit under the form, with the field marked](../decisions/011-field-errors-sit-under-the-form.md)
