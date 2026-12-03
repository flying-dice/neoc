---
type: story
importance: "Should have"
---

# Create a note as an agent

As an agent working for the person, I want to write a new note, so that I can leave the person something to keep.

## Acceptance criteria

- A note needs some text: blank text fails with "A note needs some text."
- A note may hold 20,000 characters at most; more fails with a sentence saying so.
- The note goes into the named folder (ignoring case), or the first folder when none is named; an unknown folder fails with "There is no folder called “X”."
- The result gives the new note's id and the folder's name, and open windows show the note.

## Related

- Design: [Agent notes](../designs/001-agent-notes.md)
- Decision: [Agents read, create and add, nothing more](../decisions/005-agents-read-create-and-add-nothing-more.md)
