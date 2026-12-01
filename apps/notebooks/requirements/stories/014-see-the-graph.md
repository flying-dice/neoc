---
type: story
importance: "Could have"
---

# See the graph of links

As a person using VOS, I want to see my notes as a map of their links, so that I can spot clusters and orphans.

## Acceptance criteria

- Graph, in the sidebar's Library, shows each note as a dot and each linked pair as one line, with a count of notes and links.
- Links to notes that do not exist draw no line.
- Choosing a dot opens its note; the note that was open is ringed.
- The picture is the same each time it is shown for the same notes.
- An empty notebook explains that a note is a dot and a link is a line.
- A note title too long for its label is cut with an ellipsis at the label's width, and the graph never scrolls or scales sideways.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
- Decision: [Long content stays inside its box](../decisions/012-long-content-stays-inside-its-box.md)
