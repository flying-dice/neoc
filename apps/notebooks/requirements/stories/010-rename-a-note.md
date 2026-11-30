---
type: story
importance: "Must have"
---

# Rename a note

As a person using VOS, I want to rename a note without breaking the notes that link to it, so that I can improve titles freely.

## Acceptance criteria

- Rename opens a sheet with the current title; keeping it (or changing only capitals) is allowed.
- A title cannot be blank, is at most 120 characters, cannot contain `[`, `]`, `|`, `#` or `^`, and cannot be another note's title (ignoring capitals and outer spaces).
- One sentence under the field says what is wrong, with the field in red; Save stays off until the title is valid.
- The sheet says how many other notes' links will change.
- On Save every `[[Old]]`, `[[Old|text]]` and `[[Old#Heading]]` in the notebook, the note's own included, becomes the new title, keeping its text and heading, except inside code; a leading `# Old` heading of the note itself becomes `# New`.
- The note stays open under its new title; any unsaved text is saved first, and a failed save blocks the rename; the sheet says so instead of doing nothing.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
- Decision: [Renaming a note updates the links to it](../decisions/011-renaming-updates-links.md)
