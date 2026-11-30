---
type: story
importance: "Should have"
---

# Run several sessions

As a person working in more than one place, I want to open more than one terminal, so that I can run a build in one and read logs in another.

## Acceptance criteria

- Each Terminal window has its own independent session.
- At most 8 sessions run at once.
- When all 8 are taken, a new one replaces the session that has been silent longest, but only if it has been silent for 90 seconds or more (longer than the one-a-minute timer of a throttled background page). Otherwise the new one fails with “8 terminals are open already. Close one first.”
- Output and exit news for one session never appears in another window.

## Related

- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [One window, one session](../decisions/002-one-window-one-session.md)
