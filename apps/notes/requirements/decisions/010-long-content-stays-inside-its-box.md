---
type: decision
decided_on: 2026-12-01
---

# Long content stays inside its box

Whatever a note, a folder name or a search holds, the page never scrolls or scales sideways. Text in a note wraps wherever it must, names and previews in a row are cut with an ellipsis, and a long search or folder name stays on one line in its field.

## Rationale

The Skills page, built from a design that said nothing about content wider than the screen, let one very long word make a phone page about 1,980 points wide on a 393-point screen, and the whole page could be panned and scaled sideways ([the same rule for Skills](../../../skills/requirements/decisions/009-long-content-stays-inside-its-box.md)). Notes is written by people and agents, so it will hold long links, tokens and pasted lines, and its title is whatever the first line happens to be. The design has to say what happens to them.

Notes is plain text only ([Plain text only](001-plain-text-only.md)), so there are no code blocks or tables and nothing in a note ever scrolls sideways. Each kind of content has one rule:

- **The note's text** (the first line, which is the title, and the body): wraps anywhere, including inside a long word, link or token with no space to break at, so the whole first line is always readable in the note. It sits on the white reading ground at every width.
- **A row in the list** (title, preview, folder name): one line each, cut with an ellipsis. The title is at most 120 characters ([The first line is the title](003-the-first-line-is-the-title.md)); a row is never taller because of its content.
- **A folder name** in the sidebar, the list's title bar and the Folders menu: one line, cut with an ellipsis. Wherever a confirmation names the folder (Delete Folder), the name is shown whole and wraps, because the person must see what is being deleted.
- **The search field and the New Folder name field**: one line; when the text is longer than the field, the end of what was typed stays visible, as the live field scrolls. The No Results line repeats the search in full and wraps where it must; an over-long folder name is refused with its one-sentence error.
- **Pinch zoom stays available.** The rule is that the layout is never wider than the screen, not that zoom is turned off.

## Related

- Stories: [Browse notes](../stories/001-browse-notes.md), [Write a note](../stories/002-write-a-note.md), [Find a note](../stories/003-find-a-note.md), [Add and delete folders](../stories/005-organise-in-folders.md)
- Design: [Notes window](../designs/002-notes-window.md)
