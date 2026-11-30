---
type: story
importance: "Must have"
---

# Delete a note

As a person using VOS, I want to delete a note I no longer need, so that the notebook stays tidy.

## Acceptance criteria

- Delete Note is in the note's More menu, in red and last, and asks first.
- The alert names the note and says that links to it stay and lead to a new note; Cancel leads and Delete trails in red.
- Afterwards the note is gone, the list is shown and its tags leave the sidebar when nobody carries them.
- Links to it elsewhere stay as written; following one makes a new, empty note.
- There is no undo.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Deleting a note leaves the links to it](../decisions/008-deleting-a-note-leaves-links.md)
