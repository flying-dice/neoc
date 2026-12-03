---
type: story
importance: "Must have"
---

# Complete a todo as an agent

As an agent, I want to mark a todo done, so that the person sees my work reflected.

## Acceptance criteria

- The id of a todo completes it; the result gives its id, title and done: true.
- Completing a todo that is already done succeeds and changes nothing.
- An unknown id returns "There is no such todo."
- Open windows show the change; an agent has no way to un-complete, edit or delete.

## Related

- Design: [Agent todos](../designs/001-agent-todos.md)
- Decision: [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)
