---
type: story
importance: "Could have"
---

# Tick tasks while reading

As a person using VOS, I want to tick a task in a note while reading it, so that I do not have to switch to Write.

## Acceptance criteria

- In Read, each `- [ ]` and `- [x]` item has a button that ticks or unticks it and saves the text.
- Tasks inside code blocks are text, not buttons.
- Each button says `Done` or `Not done` with the task's words.
- When the save fails, the task keeps its old state and a message says why.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Read and Write are two modes of one note](../decisions/007-read-and-write-are-two-modes.md)
