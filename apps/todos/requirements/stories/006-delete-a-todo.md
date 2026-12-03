---
type: story
importance: "Should have"
---

# Delete a todo

As a person using VOS, I want to delete a todo I no longer need, so that my lists stay honest.

## Acceptance criteria

- Delete Todo is a red row at the foot of the details and needs no confirmation.
- The todo disappears at once, the details close and a short confirmation offers Undo.
- Undo puts the todo back where it was, with its notes, day and flag.
- The button reads "Undo Delete" and ⌘Z does the same.
- The offer stays at least 10 seconds, and for as long as the pointer or keyboard focus is on it; it can also be dismissed, and it goes when its own list is deleted.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [Delete a todo at once and offer Undo](../decisions/005-delete-a-todo-at-once-and-offer-undo.md)
