---
type: decision
decided_on: 2026-11-30
---

# No editing: delete and add again

An item cannot be edited or renamed. To change a password, service or account, delete the item and add it again.

## Rationale

Editing would need rules for what happens to the old secret and to agents' view of the item. Delete and add reuses two actions that already carry the safety rules (confirmation, never overwrite).

## Related

- Story: [Add an item](../stories/006-add-an-item.md)
- Story: [Delete an item](../stories/009-delete-an-item.md)
- Design: [Keychain window](../designs/002-keychain-window.md)
