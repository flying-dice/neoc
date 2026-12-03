---
type: story
importance: "Must have"
---

# Delete a list

As a person using VOS, I want to delete a list I no longer use, so that its clutter goes with it.

## Acceptance criteria

- Delete List is offered from a list's own menu only when more than one list exists.
- An alert names the list and says its todos are deleted with it; Cancel leads and Delete is red and trails.
- Deleting removes the list and its todos, then shows All, with its todos, in every layout.
- The last remaining list cannot be deleted.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [Lists, todos and todo: three columns that collapse to a stack](../decisions/007-three-columns-that-collapse-to-a-stack.md)
- Decision: [Delete a todo at once and offer Undo](../decisions/005-delete-a-todo-at-once-and-offer-undo.md)
