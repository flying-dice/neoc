---
type: story
importance: "Could have"
---

# Confirm a multi-line paste

As a person pasting text from somewhere else, I want to be asked before several lines run at once, so that pasted text cannot run commands I have not read.

## Acceptance criteria

- Pasting more than one line asks “Paste N lines?” and says the shell runs each line as soon as it arrives. A CRLF or CR counts as one line break, and a trailing break adds no line.
- Cancel pastes nothing. Paste runs the lines.
- Pasting one line never asks.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [Ask before the risky thing](../decisions/009-ask-before-the-risky-thing.md)
