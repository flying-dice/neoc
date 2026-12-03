---
type: story
importance: "Should have"
---

# Confirm before replacing a running shell

As a person who tapped New Session by mistake, I want to be asked before a running shell is ended, so that I do not lose a long-running command.

## Acceptance criteria

- Choosing New Session… from the More menu while a shell is running asks “Start a new session?” and says the shell and what it is doing end.
- Cancel keeps the shell. New Session, in red, ends it and starts a fresh one.
- When no shell is running, New Session starts at once without asking.
- Cancel is the alert’s default answer: Return cancels, so a stray Return cannot end the shell. Command-N opens it.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [Ask before the risky thing](../decisions/009-ask-before-the-risky-thing.md)
