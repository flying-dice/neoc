---
type: story
importance: "Must have"
---

# Read a note

As a person using VOS, I want to read a note as formatted text, so that I can scan it and follow its links.

## Acceptance criteria

- Read shows the note's title once, when it last changed, its tags as chips, and the rendered text.
- The rendered text supports headings, paragraphs with line breaks, bullet and numbered lists nested by indent, task items, quotes, fenced code, rules, bold, italic, strikethrough, `==highlight==`, inline code and `http`/`https` links.
- Raw HTML is never interpreted; it is shown as text.
- A web link opens in the person's browser, not inside the window.
- A leading `# Title` that repeats the note's title is not shown twice.
- A note with no text says `Nothing Written` and points to Write.
- Choosing a tag chip or a `#tag` in the text shows the notes that carry it.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
- Decision: [Read and Write are two modes of one note](../decisions/007-read-and-write-are-two-modes.md)
