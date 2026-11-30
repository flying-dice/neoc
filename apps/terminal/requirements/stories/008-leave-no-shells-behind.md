---
type: story
importance: "Must have"
---

# Leave no shells behind

As the person who owns the host, I want a shell to end when nobody is using it, so that abandoned shells do not pile up on my machine.

## Acceptance criteria

- Closing the window ends its shell.
- A session the host has not heard from for 3 minutes is ended, and its shell with it. While the window is open it reports at least every 15 seconds.
- A window whose session ended this way says “This session has ended: the window was away for too long.” and offers New Session.
- A session ended to make room for a newer one (story 013) says “This session was ended to make room for a new one.” and offers New Session.
- Stopping the host ends every session.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
- Decision: [A session lives while its window is heard from](../decisions/005-a-session-lives-while-its-window-is-heard.md)
