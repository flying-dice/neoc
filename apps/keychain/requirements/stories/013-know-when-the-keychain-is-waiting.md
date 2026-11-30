---
type: story
importance: "Should have"
---

# Know when the keychain is waiting

As a person, I want to see that the keychain is waiting for me, so that I answer its prompt instead of thinking the app froze.

## Acceptance criteria

- Showing a password, adding and deleting each show a spinner while the keychain answers, with a line saying it may ask for permission: "Asking the keychain…" in the password row, a spinner in place of Add, "Deleting…" in place of the Delete Item row.
- The control that started the call cannot be used again until it answers; while an add is in flight the whole sheet, including Cancel, is unavailable.
- When the call answers with a refusal, the controls return with what was typed intact and the refusal is shown beside what it is about.
- An answer that arrives after the person hid the password, left the item or closed the window changes nothing.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
