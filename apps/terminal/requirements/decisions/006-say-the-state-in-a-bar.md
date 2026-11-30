---
type: decision
decided_on: 2026-11-30
---

# Say the state in a bar under the terminal

Starting, ended, failed and connection-away are one-line bars under the terminal, with a button when there is something to do. There is no banner or alert in the running state.

## Rationale

The terminal is where the person is looking and typing; a message over it hides output. A bar under it keeps what was printed readable, shows the state in one place, and gives each state one next step: New Session or Try Again.

## Related

- Story: [Know when the shell has ended](../stories/005-know-when-the-shell-ended.md)
- Story: [Recover from a failed start](../stories/006-recover-from-a-failed-start.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
