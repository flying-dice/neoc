---
type: story
importance: "Must have"
---

# Keep heavy output from freezing the window

As a person who ran a command that prints without end, I want the window to stay usable, so that I can interrupt it.

## Acceptance criteria

- A command that prints endlessly does not freeze the window, and Ctrl-C still interrupts it.
- Output waits at the host when the window has not drawn it yet, rather than being dropped, up to 256 KiB ahead.
- Typed input is queued, up to 1 MiB, for a shell that is not reading it.

## Related

- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
