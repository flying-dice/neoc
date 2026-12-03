---
type: story
importance: "Should have"
---

# Delete a note forever

As a person using VOS, I want to remove a deleted note for good, so that something I no longer want is really gone.

## Acceptance criteria

- Delete on a deleted note asks first, in an alert titled "Delete This Note Forever?" that says it cannot be brought back; Cancel leads and Delete is red and trails.
- Confirming removes the note; cancelling changes nothing.
- Only a note already in Recently Deleted can be removed this way.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [Keep deleted notes for 30 days](../decisions/004-keep-deleted-notes-for-30-days.md)
