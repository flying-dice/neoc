---
type: decision
decided_on: 2026-11-30
---

# Delete removes the password itself

Deleting an item removes the password from the machine's keychain, not only from the app's list, after a confirmation that says so.

## Rationale

A list entry with the password left behind would be a hidden copy. The alert states the consequence in the person's terms, including that other programs using the password lose it, and is the only guard, since there is no undo.

## Related

- Story: [Delete an item](../stories/009-delete-an-item.md)
- Design: [Keychain window](../designs/002-keychain-window.md)
