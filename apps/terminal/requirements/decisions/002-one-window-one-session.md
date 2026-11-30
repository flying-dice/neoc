---
type: decision
decided_on: 2026-11-30
---

# One window, one session

A Terminal window holds one session. More sessions mean more windows; there are no tabs or split panes inside a window.

## Rationale

VOS already has windows, and each window is independent. A tab bar would duplicate the window manager and add a list to a surface that is one long conversation with a shell. Up to 8 sessions may run at once across windows.

## Related

- Story: [Open a shell](../stories/001-open-a-shell.md)
- Story: [Run several sessions](../stories/013-run-several-sessions.md)
- Story: [Check what I am running in](../stories/014-check-what-i-am-running-in.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
