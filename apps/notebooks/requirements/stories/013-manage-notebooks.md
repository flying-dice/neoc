---
type: story
importance: "Must have"
---

# Manage notebooks

As a person using VOS, I want separate notebooks, so that unrelated notes and their links stay apart.

## Acceptance criteria

- The sidebar shows the open notebook and how many notes it holds; choosing it lists every notebook with the open one checked.
- Choosing another notebook shows its notes, tags and graph, with no note open and no search or filter.
- New Notebook asks for a name of at most 60 characters that no other notebook has (ignoring capitals); one sentence says what is wrong; Add stays off until valid.
- A new notebook opens empty.
- Delete Notebook asks first, saying its notes are deleted with it; it is unavailable when only one notebook is left.
- There is always at least one notebook.
- A notebook name too long for its row (up to 60 characters) is cut with an ellipsis, and a message that quotes it wraps within the screen.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Notebooks keep notes and links apart](../decisions/002-notebooks-keep-notes-apart.md)
- Decision: [Long content stays inside its box](../decisions/012-long-content-stays-inside-its-box.md)
