---
type: decision
decided_on: 2026-11-30
---

# Keep agents out of the terminal

Terminal offers no agent operation. Every operation of its service is private to the Terminal window.

## Rationale

A terminal is the host user’s own shell, and anyone who can open the app gets it. Handing the same power to an agent would let a prompt, not a person, run commands as the host user. If agents are ever given shell access it needs its own design: a visible, limited, logged operation, not this one.

## Related

- Story: [Let agents use the terminal](../stories/018-agents-and-shells.md)
- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
