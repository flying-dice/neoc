---
type: story
importance: "Must have"
---

# Inspect a process

As a person who has found a suspicious program, I want to see everything about it, so that I know what it is before I end it.

## Acceptance criteria

- Choosing a row shows its state, user, CPU, memory, virtual memory, running time, full command and executable.
- With nothing chosen the inspector says "No Process Selected" and "Pick a process to see its details and end it."
- The inspector updates in place with each reading, without losing the choice.
- A system process that cannot be ended can still be inspected.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Say why ending is unavailable instead of hiding it](../decisions/005-say-why-ending-is-unavailable.md)
