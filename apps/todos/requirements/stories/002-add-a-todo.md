---
type: story
importance: "Must have"
---

# Add a todo

As a person using VOS, I want to type a todo and add it, so that I capture it before I forget.

## Acceptance criteria

- The new-todo field is at the foot of every list except Completed.
- Add stays unavailable while the field is blank; Return also adds.
- A todo added inside one of my lists goes into that list. Added in a smart list it goes into the first list.
- A todo added in Today or Scheduled is due today; added in Flagged it is flagged.
- A title of 500 characters is accepted; a longer one is refused and a sentence says so.
- After adding, the field is empty and ready for the next todo.
- If adding fails, the text stays in the field.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [The list you are in decides where a new todo goes](../decisions/006-where-a-new-todo-goes.md)
- Decision: [Dates are days, not times](../decisions/003-dates-are-days-not-times.md)
