---
type: story
importance: "Should have"
---

# Start fresh after a reload

As a person who reloads the app, I want a clean, working terminal, so that a stale session never confuses me.

## Acceptance criteria

- Reloading the window starts a new session on an empty screen.
- The previous session ends when the old page unloads, and at the latest after 3 minutes without word from it.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [A session lives while its window is heard from](../decisions/005-a-session-lives-while-its-window-is-heard.md)
