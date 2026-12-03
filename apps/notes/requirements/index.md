---
type: requirements-index
status: "DRAFT"
---

# Notes product requirements

Notes is where a person writes, finds and keeps plain-text notes in folders, and where agents list, read, create and add to them.

## Objective

Let a person capture a thought in seconds and trust it is kept, and let an agent read the person's notes and leave notes of its own without being able to lose any.

## Context

A note is plain text in one folder. Its title and preview come from its first lines. Notes are saved as they are typed, pinned notes sit on top, and deleted notes wait 30 days in Recently Deleted. People use the Notes window, which follows iPadOS Notes. Agents use four operations.

Grounded in one read of the current app, done at the owner's request, and in iPadOS conventions (Judgement). The vault describes the intended product; where it differs from today's app, the difference is not a defect. There is no user research.

## Stories

- [Browse notes](stories/001-browse-notes.md)
- [Write a note](stories/002-write-a-note.md)
- [Find a note](stories/003-find-a-note.md)
- [Pin a note](stories/004-pin-a-note.md)
- [Add and delete folders](stories/005-organise-in-folders.md)
- [Move a note to another folder](stories/006-move-a-note.md)
- [Delete and recover a note](stories/007-delete-and-recover.md)
- [Delete a note forever](stories/008-delete-forever.md)
- [Recover from a failure](stories/009-recover-from-a-failure.md)
- [See what agents change](stories/010-follow-agent-changes.md)
- [List notes as an agent](stories/011-list-notes-as-an-agent.md)
- [Read a note as an agent](stories/012-read-a-note-as-an-agent.md)
- [Create a note as an agent](stories/013-create-a-note-as-an-agent.md)
- [Add to a note as an agent](stories/014-add-to-a-note-as-an-agent.md)

## Designs

- [Agent notes](designs/001-agent-notes.md) (API proposal)
- [Notes window](designs/002-notes-window.md) (UI; Swift prototype in [prototype/Notes.swift](prototype/Notes.swift))

## Decisions

- [Plain text only](decisions/001-plain-text-only.md)
- [Save as you type](decisions/002-save-as-you-type.md)
- [The first line is the title](decisions/003-the-first-line-is-the-title.md)
- [Keep deleted notes for 30 days](decisions/004-keep-deleted-notes-for-30-days.md)
- [Agents read, create and add, nothing more](decisions/005-agents-read-create-and-add-nothing-more.md)
- [Search covers every folder](decisions/006-search-covers-every-folder.md)
- [Folders, notes and note: three columns that collapse to a stack](decisions/007-three-columns-that-collapse-to-a-stack.md)
- [A blank note is not kept](decisions/008-a-blank-note-is-not-kept.md)
- [Deleting a folder sends its notes to Recently Deleted](decisions/009-deleting-a-folder-deletes-its-notes-into-recently-deleted.md)
- [Long content stays inside its box](decisions/010-long-content-stays-inside-its-box.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each note's title, time, preview, folder and pinned state, the result of save, delete, recover and move (the same message that is shown), and every error. Menus and overlays close with Escape.
- **Responsive layout.** Three columns from 900 points wide, two with a folders button from 700, a stack of full-width columns below that. Every function stays available at every width down to 360 by 420.
- **Reliability.** A failed or refused save never loses what was typed. Notes persist across closing and reopening the window.
- **Freshness.** A note an agent created or added to appears in an open window within 5 seconds, and a refresh never overwrites text the person has typed and not yet saved.
- **Limits.** A note holds at most 20,000 characters, a folder name 60, a title shows 120, and an agent's search words at most 100. Lengths count characters as a person sees them (a letter with an accent, or an emoji, is one). Each limit is enforced the same way whoever makes the change.
- **Time.** Dates and times use the person's own locale and clock.
- **Content.** Notes are plain text only.
- **No sideways overflow.** At every supported width, down to 360 by 420, the page never scrolls or scales sideways, whatever a note, a folder name or a search holds, and pinch zoom stays available. Long unbroken text (a word, link or token) wraps within the note; a title, preview or folder name in a row, the sidebar, the title bar or the Folders menu is cut with an ellipsis, and its full text is in the note or the delete confirmation; a search or folder name too long for its field stays on one line showing its end. Notes is plain text, so there are no code blocks or tables to scroll. See [Long content stays inside its box](decisions/010-long-content-stays-inside-its-box.md).

## Out of Scope

- Rich text, checklists, tables, attachments, scanning, drawing and links between notes.
- Sub-folders, tags, sorting options, multi-select, drag and drop, export, sharing and locked notes.
- Version history, undo across sessions and merging edits from several windows.
- Agents deleting, pinning, moving or editing notes in place, or making folders.

## Open questions

- Should folders be renamable, and reorderable? Neither is described today.
- Should a folder's Delete Folder action sit in a menu with other folder actions (rename, for one) once there are any?
- Should a note keep a created date as well as an edited date?
- When two windows (or a window and an agent) change the same note, should the later save warn rather than win? See [Known limits](designs/002-notes-window.md#known-limits-and-decisions-needed).
- Should agents be able to delete, pin or move notes, or make folders, so they can tidy up after themselves? See [Agents read, create and add, nothing more](decisions/005-agents-read-create-and-add-nothing-more.md).
- Should Recently Deleted rows say which folder a note will return to? See [Known limits](designs/002-notes-window.md#known-limits-and-decisions-needed).
- Should search reach Recently Deleted? See [Known limits](designs/002-notes-window.md#known-limits-and-decisions-needed).
- Should the list stop at the 2,000 most recently edited notes, and should the person be told when it does?
- Should Recently Deleted show how many days each note has left, and should the 30 days be changeable?
- Should the folders column be hideable at wide widths too? See [Known limits](designs/002-notes-window.md#known-limits-and-decisions-needed).
- Should agents be able to read the folder list, and to pass a note's pinned state to `create_note`? See [Agent notes](designs/001-agent-notes.md).
- Should a note's body offer any formatting, such as checklists? Out of scope for now. See [Plain text only](decisions/001-plain-text-only.md).
