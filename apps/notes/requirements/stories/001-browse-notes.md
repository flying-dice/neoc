---
type: story
importance: "Must have"
---

# Browse notes

As a person using VOS, I want my notes listed with the newest first under date headings, so that I can find what I wrote lately.

## Acceptance criteria

- Each note shows a title (the first non-blank line, at most 120 characters, or "New Note" when there is none), its time, and a preview (the second non-blank line, or "No additional text").
- Pinned notes come first under a Pinned heading. The rest are grouped Today, Yesterday, Previous 7 Days, Previous 30 Days, then the month (this year) or the year, newest edit first inside each group.
- The time reads as the clock time for today, "Yesterday", the weekday within the last week, and otherwise as a date, in the person's own locale and clock.
- All Notes lists every note outside Recently Deleted and each row names its folder; choosing a folder lists only that folder's notes.
- A count under the list reads "1 Note" or "N Notes".
- With no notes, the list says how to start one.
- A title, preview or folder name too long for its row is cut with an ellipsis on its own single line (the whole first line is in the note), a row is never taller for it, and the list never scrolls or scales sideways at any width down to 360.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [The first line is the title](../decisions/003-the-first-line-is-the-title.md)
- Decision: [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md)
- Decision: [Folders, notes and note: three columns that collapse to a stack](../decisions/007-three-columns-that-collapse-to-a-stack.md)
