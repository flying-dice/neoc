---
type: decision
decided_on: 2026-11-30
---

# Field errors sit under the form, with the field marked

An error is one sentence in the footer under the form, and the field it is about is marked in red with a glyph. There is no banner. The confirming button is unavailable until the form is valid, and a blank field is not an error.

## Rationale

This is how iPadOS forms behave and the vault's field-level validation rule. Backend refusals (a missing folder) appear the same way, so the person does not meet two kinds of error.

## Related

- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Edit a site](../stories/005-edit-a-site.md)
- Story: [Keep or discard unsaved changes](../stories/008-keep-or-discard-unsaved-changes.md)
- Design: [Pages window](../designs/002-pages-window.md)
