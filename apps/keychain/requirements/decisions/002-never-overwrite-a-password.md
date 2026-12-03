---
type: decision
decided_on: 2026-11-30
---

# Never overwrite a password

Adding an item never replaces a password the keychain already holds for that service and account, from the window or from an agent.

## Rationale

The keychain may hold items kept by other programs. Replacing one silently could lock the person out of something. The way to change a password is to delete the item and add it again, a deliberate act.

## Related

- Story: [Add an item](../stories/006-add-an-item.md)
- Story: [Add an item as an agent](../stories/012-add-an-item-as-an-agent.md)
- Design: [Agent keychain](../designs/001-agent-keychain.md)
