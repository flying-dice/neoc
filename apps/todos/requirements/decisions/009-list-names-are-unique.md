---
type: decision
decided_on: 2026-11-30
---

# List names are unique

A list name is unique, ignoring letter case and surrounding spaces, and is at most 60 characters.

## Rationale

Agents find a list by its name. With duplicates they would silently get the first, putting todos in a list the person did not intend.

## Related

- Story: [Add a list](../stories/007-add-a-list.md)
- Story: [List todos as an agent](../stories/011-list-todos-as-an-agent.md)
- Story: [Add a todo as an agent](../stories/012-add-a-todo-as-an-agent.md)
- Design: [Todos window](../designs/002-todos-window.md)
