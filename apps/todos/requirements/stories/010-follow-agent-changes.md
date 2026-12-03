---
type: story
importance: "Should have"
---

# Follow changes an agent makes

As a person using VOS, I want the open window to follow todos an agent adds or completes, so that I never act on a stale board.

## Acceptance criteria

- When an agent adds or completes a todo, the open window shows it without any action.
- If the todo I have open is completed by an agent, its details close.
- If my open list is deleted elsewhere, the window shows All.
- The window also reloads when the host connection comes back.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)
