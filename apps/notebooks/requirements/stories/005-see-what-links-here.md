---
type: story
importance: "Should have"
---

# See what links here

As a person using VOS, I want to see which notes link to the one I am reading, so that I find the context around it.

## Acceptance criteria

- Below a note in Read, `Linked from` lists every other note in the notebook that links to it, with the line that mentions it.
- Links to a note by its `|shown` text or `#heading` count.
- Choosing an entry opens that note.
- When nothing links here, the section says so and shows how to link (`[[Title]]`).
- A note that does not exist yet lists its backlinks as soon as someone follows the link and makes it.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
- Decision: [Deleting a note leaves the links to it](../decisions/008-deleting-a-note-leaves-links.md)
