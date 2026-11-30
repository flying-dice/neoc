---
type: story
importance: "Must have"
---

# Complete and restore a todo

As a person using VOS, I want to tick a todo off and bring it back, so that finishing is easy and a slip is cheap.

## Acceptance criteria

- Each row has a checkbox at least 44 points square that completes the todo.
- A completed todo leaves the open lists and appears at the top of Completed.
- In Completed the checkbox restores the todo to its list in its original place.
- If the completed todo was open in the details, the details close.
- Completed titles are dimmed and show their list.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [Completed todos leave the open lists](../decisions/008-completed-todos-leave-open-lists.md)
- Decision: [Lists, todos and todo: three columns that collapse to a stack](../decisions/007-three-columns-that-collapse-to-a-stack.md)
