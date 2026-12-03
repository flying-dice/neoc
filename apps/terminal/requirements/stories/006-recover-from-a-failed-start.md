---
type: story
importance: "Must have"
---

# Recover from a failed start

As a person whose shell could not be started, I want to be told why and to try again, so that I am not left with a blank window.

## Acceptance criteria

- The bar shows the host’s sentence, for example “8 terminals are open already. Close one first.”, or “The shell could not be started.” when there is none.
- The terminal is empty and the bar has a Try Again button that starts a shell.
- The failure sentence is a plain sentence a person can act on, not a code.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Design: [Terminal sessions](../designs/001-terminal-sessions.md)
- Decision: [Say the state in a bar under the terminal](../decisions/006-say-the-state-in-a-bar.md)
