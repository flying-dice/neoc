---
type: decision
decided_on: 2026-11-30
---

# Notes are Markdown; links and tags live in the text

A note is Markdown. A link is `[[Title]]` and a tag is `#tag`, written in the text. There is no separate field for either, so a person and an agent edit the same thing and neither can drift from the other.

## Rationale

Writing a link or a tag is typing, not filling a form, and the text stays readable anywhere. The cost is that the app must read the text to know a note's links and tags, and must ignore them inside code.

## Related

- Story: [Write a note](../stories/002-write-a-note.md)
- Story: [Read a note](../stories/003-read-a-note.md)
- Story: [Link notes](../stories/004-link-notes.md)
- Story: [Tag notes and browse by tag](../stories/006-tag-and-browse-by-tag.md)
- Story: [See the graph of links](../stories/014-see-the-graph.md)
- Design: [Notebooks window](../designs/002-notebooks-window.md)
