---
type: story
importance: "Should have"
---

# Check what I am running in

As a person unsure what the terminal is, I want to see the shell, folder, terminal type and size, so that I know what environment my commands run in.

## Acceptance criteria

- The Session button opens a read-only sheet with the shell, where it started, the terminal type, the size in columns and rows, the scrollback length and the status.
- The sheet says closing the window ends the session.
- Done closes the sheet. Nothing in it can be edited. Command-I opens it.
- The size reads as columns and rows, for example “123 columns, 32 rows”, and the status uses the same words as the bar (Running, Connection away, Shell exited, Session ended, Could not start).

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [One window, one session](../decisions/002-one-window-one-session.md)
