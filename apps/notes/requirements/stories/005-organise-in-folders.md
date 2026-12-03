---
type: story
importance: "Must have"
---

# Add and delete folders

As a person using VOS, I want folders for my notes, so that related notes sit together.

## Acceptance criteria

- A first folder called Notes exists from the start and cannot be deleted.
- New Folder opens a sheet with one name field; Add is unavailable while the name is blank.
- A name already in use, ignoring case, is refused with one sentence under the field naming it; so are "All Notes" and "Recently Deleted", and a name over 60 characters.
- Adding a folder shows it at once, empty.
- The sidebar lists All Notes, each folder, and Recently Deleted, each with its note count.
- Delete Folder (offered in the list for every folder but the first) asks first and says how many notes with text go to Recently Deleted; afterwards the notes are in Recently Deleted (blank ones are gone) and the window shows All Notes.
- A folder name too long for the sidebar, the list's title bar, a row or the Folders menu is cut with an ellipsis; the delete confirmation names the folder in full, wrapping where it must; the New Folder name field stays on one line and shows the end of what was typed.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [Deleting a folder sends its notes to Recently Deleted](../decisions/009-deleting-a-folder-deletes-its-notes-into-recently-deleted.md)
- Decision: [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md)
