---
type: story
importance: "Should have"
---

# Keep or discard an unsaved item

As a person who changed their mind, I want leaving the sheet to ask only when I have typed something, so that I neither lose text by accident nor get nagged.

## Acceptance criteria

- Cancel with all three fields empty closes the sheet at once.
- Cancel after typing in any field, including only the password, asks: Discard Changes (red) or Keep Editing.
- Keep Editing, Escape and an outside click keep the sheet and its text; Discard Changes closes it and adds nothing.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
