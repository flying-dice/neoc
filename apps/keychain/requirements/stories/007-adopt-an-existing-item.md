---
type: story
importance: "Must have"
---

# Add an item the keychain has

As a person whose keychain already holds a password, I want it listed here without retyping it, so that I can see and manage it.

## Acceptance criteria

- Adding with the password left empty lists the item if the keychain holds one for that service and account.
- Nothing in the keychain changes when an item is adopted.
- If the keychain holds none, the sheet refuses with "The keychain has no password for this service and account. Type one to keep it.".
- The sheet's footer says "Leave the password empty for an item the keychain already has." until an error replaces it.

## Related

- Design: [Keychain window](../designs/002-keychain-window.md)
- Decision: [An empty password adopts an existing item](../decisions/007-an-empty-password-adopts.md)
