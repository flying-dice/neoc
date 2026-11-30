---
type: story
importance: "Should have"
---

# Keep or discard an unfinished registration

As a person who typed half a form, I want to be asked before it is thrown away, so that I do not lose work by accident.

## Acceptance criteria

- Cancel or Escape on an untouched form closes it at once.
- Cancel or Escape on a form with any text asks “You have unsaved changes.” with Discard Changes and Keep Editing.
- Keep Editing leaves every typed value in place; Discard Changes closes the form and adds nothing.
- At regular widths the question is a popover under Cancel; at compact widths it is an action sheet.

## Related

- Design: [Services window](../designs/002-services-window.md)
