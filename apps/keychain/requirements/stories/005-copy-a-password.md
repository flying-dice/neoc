---
type: story
importance: "Could have"
---

# Copy a password

As a person filling in a login elsewhere, I want to copy a password, so that I do not retype it.

## Acceptance criteria

- Copy Password appears only while the password is shown, and confirms with "Copied".
- Copy Account is always available in the item's More menu and does not show the password.
- The copy is marked concealed so clipboard managers skip it.
- Hide, leaving the item and closing the window take the copy off the clipboard if it is still there.
- Hiding the password removes Copy Password and the confirmation.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [Reveal only on request](../decisions/004-reveal-only-on-request.md)
