---
type: decision
decided_on: 2026-11-30
---

# Delete a todo at once and offer Undo

Delete Todo removes a todo at once, with no confirmation, and offers Undo for at least 10 seconds (longer while the pointer or focus is on it), also on ⌘Z.

## Rationale

A confirmation on every delete trains people to tap through it. Undo is cheaper than a question and recovers an accidental tap. Deleting a list removes many todos, so it asks. This is a proposal: how long the offer stays is an open question.

## Related

- Story: [Delete a todo](../stories/006-delete-a-todo.md)
- Story: [Delete a list](../stories/008-delete-a-list.md)
- Design: [Todos window](../designs/002-todos-window.md)
