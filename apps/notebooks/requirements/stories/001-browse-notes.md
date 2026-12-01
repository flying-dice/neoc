---
type: story
importance: "Must have"
---

# Browse notes

As a person using VOS, I want to see the notes of a notebook with enough detail to tell them apart, so that I can pick one without opening each.

## Acceptance criteria

- Each note is a row with a coloured tile, its title, a star when bookmarked, up to two lines of excerpt, and a line with when it last changed and its tags.
- Bookmarked notes come first; the rest follow with the most recently changed first.
- The time reads as the clock time for today (`14:05`), `Yesterday`, or a date such as `9 Jun 2026`.
- The excerpt is the first line that is not a heading, with Markdown marks removed and cut at 160 characters; a note with only headings shows its first heading.
- The tile takes its colour from the note's first tag, so notes that share a tag share a colour; a note with no tag is gray; a note titled with a date shows a calendar glyph.
- A count above the list says how many notes it shows; the open note stays highlighted.
- A notebook with no notes explains what a note is and offers New Note.
- The list updates by itself when the app reconnects to VOS, or when an agent adds or changes a note.
- A note title too long for its row is cut with an ellipsis, an excerpt takes at most two lines, the line of time and tags is one line cut with an ellipsis, and the list never scrolls or scales sideways at any width down to 360.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Library, notes and note: three columns that collapse to a stack](../decisions/006-library-notes-note-three-columns.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
- Decision: [Long content stays inside its box](../decisions/012-long-content-stays-inside-its-box.md)
