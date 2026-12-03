---
type: story
importance: "Must have"
---

# Open a shell

As a person using VOS, I want open Terminal and get a working shell in one window, so that I can start typing commands straight away.

## Acceptance criteria

- Opening Terminal shows one terminal that fills the window. There is no tab bar, sidebar or list.
- While the shell starts, a status bar under the terminal shows a spinner and “Starting the shell…”.
- When the shell is ready, the bar goes away, a prompt and a steady cursor show, and typing goes to the shell.
- The shell is the host user’s own login shell, started in their home folder, with the terminal type `xterm-256color`.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [One window, one session](../decisions/002-one-window-one-session.md)
- Decision: [One full-width column, no sidebar or list](../decisions/003-one-column-no-sidebar.md)
