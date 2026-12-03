---
type: story
importance: "Should have"
---

# Follow a program's parent and children

As a person tracing where a program came from, I want to move from a process to its parent and children, so that I can see what started it and what it started.

## Acceptance criteria

- The inspector shows the parent, when it is running, and every child, ordered by PID.
- Choosing the parent or a child makes it the chosen process and shows its inspector.
- A process with no parent (the first process on the machine) shows "None"; a parent that is no longer running shows "Not running" and is not followable.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
