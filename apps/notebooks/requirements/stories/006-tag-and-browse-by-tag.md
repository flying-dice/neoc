---
type: story
importance: "Must have"
---

# Tag notes and browse by tag

As a person using VOS, I want to tag a note by writing `#tag` and browse by tag, so that I can gather notes without folders.

## Acceptance criteria

- `#tag` in a note's text tags it; tags are lower-cased and use letters, digits, `_`, `-` and `/`; a tag cannot be all digits, so `#1` is not a tag.
- Headings (`# Title`), URL fragments, link headings (`[[Note#Heading]]`) and code never make tags.
- The sidebar lists every tag in the notebook with how many notes carry it, in name order.
- Choosing a tag shows its notes in the list; the same tag in a note's chips or text does the same.
- Choosing a tag that the open note does not carry closes the note, so the open note is always in the list.
- A tag nobody carries any more returns the window to All Notes.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notes are Markdown; links and tags live in the text](../decisions/001-notes-are-markdown.md)
