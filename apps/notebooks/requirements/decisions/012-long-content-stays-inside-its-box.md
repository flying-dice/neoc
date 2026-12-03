---
type: decision
decided_on: 2026-12-01
---

# Long content stays inside its box

Whatever a note contains, the page never scrolls or scales sideways. Prose wraps wherever it must, titles, names and chips are cut with an ellipsis, and code blocks and tables scroll sideways inside their own box.

## Rationale

The first phone build of the Skills page, which has the same kind of content, let one very long word or URL in the text make the detail column about 1,980 points wide on a 393-point screen, and the whole page could be panned and scaled sideways. Nothing in the Skills stories, prototype or review had a rule for content wider than the screen, so nothing caught it. Notebooks has the same exposure: a note is written by people and agents, so it will contain long lines, URLs, link labels and tags, and its links and tags are text that can be any length.

Choices, each one the rule for its kind of content:

- **Prose** (paragraphs, headings, list and task items, quotes, link labels, the line shown under Linked from, and the message under an empty search): wraps anywhere, including inside a word or URL with no break.
- **The open note's title** wraps in full in Read, so a title of up to 120 characters is always readable once. In Write it shows two lines and then an ellipsis, because the text is what is being edited.
- **Titles in a row** (the list, Linked from, Go to Note), **tag names and chips**, **a notebook name** in the Library or in the switcher: one line, cut at the end with an ellipsis. The whole text is in the note, in Read.
- **Code blocks and tables** as rendered in Read: they keep their lines and scroll sideways inside their own box, with the scroll indicator showing there is more. Wrapping a code line or a table row would change what it says. A table is a run of lines that start with `|`; it is read as a table, not as a paragraph of pipes.
- **Write** (the text area): every line wraps, a code block's lines included, because here the note is shown as text, not as a code block. Nothing in it scrolls sideways.
- **The search field** shows one line. A long term is cut at the start, so the end the person is typing stays in view; the live field scrolls inside itself. The message under an empty result wraps.
- **Graph labels** are cut with an ellipsis at 96 points. Their overlaps at narrow widths are a separate known limit.
- **Pinch zoom stays available.** The rule is about the layout never being wider than the screen, not about disabling zoom.

## Related

- Stories: [Browse notes](../stories/001-browse-notes.md), [Write a note](../stories/002-write-a-note.md), [Read a note](../stories/003-read-a-note.md), [Link notes](../stories/004-link-notes.md), [Tag notes and browse by tag](../stories/006-tag-and-browse-by-tag.md), [Find a note](../stories/007-find-a-note.md), [Manage notebooks](../stories/013-manage-notebooks.md), [See the graph of links](../stories/014-see-the-graph.md)
- Design: [Notebooks window](../designs/002-notebooks-window.md)
