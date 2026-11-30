---
type: story
importance: "Must have"
---

# List todos as an agent

As an agent, I want to list the person's todos, so that I know what is open before I add or finish anything.

## Acceptance criteria

- With no input, the result is every open todo in the order added, each with its id, title, list name, notes, day, flag and done state.
- A list name narrows it; the name matches in any letter case and ignores surrounding spaces.
- An unknown list name returns "There is no list called X."
- completed: true returns done todos instead, most recent first, at most 500.
- The operation changes nothing.

## Related

- Design: [Agent todos](../designs/001-agent-todos.md)
- Decision: [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)
