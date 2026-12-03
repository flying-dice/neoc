---
type: story
importance: "Must have"
---

# Know when the shell has ended

As a person whose shell exited or was ended, I want to see that it has ended and why, and to start another, so that I am never typing into a dead terminal.

## Acceptance criteria

- When the shell exits with code 0 the bar says “The shell exited.” With another code it says “The shell exited with code N.” When a signal ended it, it says “The shell was ended (SIGNAL).”
- The output stays on screen as it was, the cursor goes, and typing is ignored.
- The bar has a New Session button that clears the screen and starts a fresh shell.
- When no shell is running, Tab moves focus to the New Session button instead of going to the terminal.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [Say the state in a bar under the terminal](../decisions/006-say-the-state-in-a-bar.md)
