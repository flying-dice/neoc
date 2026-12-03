---
type: story
importance: "Must have"
---

# Read a note as an agent

As an agent, I want to read one note by its title, so that I get its text and what links to it.

## Acceptance criteria

- `read_note` takes a title (any capitals) and an optional notebook, and returns the title as stored, the notebook, the Markdown body and `linkedFrom`, the titles of notes that link to it.
- An unknown notebook or note is an error with its own sentence.
- Links never cross notebooks.
- Nothing is changed.

## Related

- Design: [Agent notes](../designs/001-agent-notes.md) (API proposal)
- Decision: [Agents read and write notes, but do not restructure them](../decisions/005-agents-read-and-write-but-do-not-restructure.md)
