---
type: story
importance: "Should have"
---

# Add to a note as an agent

As an agent working for the person, I want to add text to the end of a note, so that I can keep a running record without rewriting it.

## Acceptance criteria

- The text is added on a new line (no extra blank line when the note already ends with one) and the Edited time moves.
- A missing note fails with "There is no such note."; a deleted note fails with "A deleted note cannot be changed: recover it first."; blank text fails with "There is nothing to add."
- When the result would pass 20,000 characters it fails with a sentence saying so and the note is unchanged.
- The result gives the id and the title.

## Related

- Design: [Agent notes](../designs/001-agent-notes.md)
- Decision: [Agents read, create and add, nothing more](../decisions/005-agents-read-create-and-add-nothing-more.md)
