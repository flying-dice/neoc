---
type: decision
decided_on: 2026-11-30
---

# Hold what is typed while the connection is away

While the host does not answer, typing and the size are kept and sent in order when the connection returns. The session keeps going.

## Rationale

Dropping keystrokes is worse than sending them late, and restarting the shell loses the person’s place. The bar says plainly that typing is held.

## Related

- Story: [Keep going through a dropped connection](../stories/007-keep-going-through-a-dropped-connection.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
