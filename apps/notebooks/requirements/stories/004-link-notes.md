---
type: story
importance: "Must have"
---

# Link notes

As a person using VOS, I want to link one note to another by writing its title, so that my notes form a web I can walk through.

## Acceptance criteria

- `[[Title]]`, `[[Title|shown text]]` and `[[Title#Heading]]` link to the note called Title in the same notebook; titles match ignoring capitals.
- A link in Read is tinted; a link to a note that does not exist yet is drawn fainter and dotted.
- Following a link opens the note; following a link to a missing note makes it, empty and open in Write.
- Text inside inline code or a fenced code block has no links.
- A link never leads to a note in another notebook.
- A link whose title could not be a note's title (over 120 characters) makes nothing and says why.
- A link label or title longer than the line wraps within the screen, and the link stays one run the person can choose.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
- Decision: [Notebooks keep notes and links apart](../decisions/002-notebooks-keep-notes-apart.md)
- Decision: [A link to a missing note is allowed and makes the note when followed](../decisions/003-a-missing-note-is-a-link-to-be-made.md)
- Decision: [Long content stays inside its box](../decisions/012-long-content-stays-inside-its-box.md)
