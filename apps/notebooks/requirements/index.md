---
type: requirements-index
status: "DRAFT"
---

# Notebooks product requirements

Notebooks is where people write notes in Markdown that link to each other, and where agents read and add to the same notes.

## Objective

Let a person capture thoughts quickly and find their way back through links, tags and search, without ever losing what they wrote. Let an agent read the notes, and add to them, without being able to break the person's web of links.

## Context

A **notebook** holds **notes**. A note has a title, Markdown text, an optional bookmark, a last-changed time, and the tags and links written in its text: `[[Title]]` links to another note in the notebook (the target need not exist yet) and `#tag` tags the note. People use the Notebooks window; agents use four operations, three that read and one that writes.

Grounded in a brief of what the current app does (people write and read notes, link and tag them, search, keep several notebooks; agents list, read, write and search), gathered in one research pass at the user's request, and in the Skills and Calculator vaults for structure. The vault describes the **intended product**: where a story differs from today's behaviour, that is not a defect, and the difference is called out in a decision or an open question. Storage, wire formats and code structure are not described here.

## Stories

- [Browse notes](stories/001-browse-notes.md)
- [Write a note](stories/002-write-a-note.md)
- [Read a note](stories/003-read-a-note.md)
- [Link notes](stories/004-link-notes.md)
- [See what links here](stories/005-see-what-links-here.md)
- [Tag notes and browse by tag](stories/006-tag-and-browse-by-tag.md)
- [Find a note](stories/007-find-a-note.md)
- [Go to a note by name](stories/008-go-to-a-note.md)
- [Open today's note](stories/009-open-todays-note.md)
- [Rename a note](stories/010-rename-a-note.md)
- [Bookmark a note](stories/011-bookmark-a-note.md)
- [Delete a note](stories/012-delete-a-note.md)
- [Manage notebooks](stories/013-manage-notebooks.md)
- [See the graph of links](stories/014-see-the-graph.md)
- [Tick tasks while reading](stories/015-tick-tasks.md)
- [Recover from a failure or an outside change](stories/016-recover-from-a-failure.md)
- [List notes as an agent](stories/017-list-notes-as-an-agent.md)
- [Read a note as an agent](stories/018-read-a-note-as-an-agent.md)
- [Write a note as an agent](stories/019-write-a-note-as-an-agent.md)
- [Search notes as an agent](stories/020-search-notes-as-an-agent.md)

## Designs

- [Agent notes](designs/001-agent-notes.md) (API proposal)
- [Notebooks window](designs/002-notebooks-window.md) (UI; Swift prototype in [prototype/Notebooks.swift](prototype/Notebooks.swift))

## Decisions

- [Notes are Markdown; links and tags live in the text](decisions/001-notes-are-markdown.md)
- [Notebooks keep notes and links apart](decisions/002-notebooks-keep-notes-apart.md)
- [A link to a missing note is allowed and makes the note when followed](decisions/003-a-missing-note-is-a-link-to-be-made.md)
- [Save automatically and never lose typing](decisions/004-save-automatically.md)
- [Agents read and write notes, but do not restructure them](decisions/005-agents-read-and-write-but-do-not-restructure.md)
- [Library, notes and note: three columns that collapse to a stack](decisions/006-library-notes-note-three-columns.md)
- [Read and Write are two modes of one note](decisions/007-read-and-write-are-two-modes.md)
- [Deleting a note leaves the links to it](decisions/008-deleting-a-note-leaves-links.md)
- [Titles name notes](decisions/009-titles-name-notes.md)
- [Today's note is named by the local date](decisions/010-todays-note-is-named-by-the-date.md)
- [Renaming a note updates the links to it](decisions/011-renaming-updates-links.md)
- [Long content stays inside its box](decisions/012-long-content-stays-inside-its-box.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each note's title, time, excerpt and tags, each task's state, each field's error, the save status, and the result of copy, delete and save. Text is at least 4.5:1 against its surface and graphics at least 3:1, in light and dark.
- **Responsive layout.** Three columns from 900 points wide, two with a Library button from 700, a stack of full-width columns below that. Every function stays available at every width, down to 360 by 420.
- **Reliability.** A failed save never loses what was typed, and the person cannot leave a note whose save is failing. Notes, notebooks, bookmarks and the text persist across closing and reopening the window.
- **Limits.** Notebook name at most 60 characters; note title at most 120; note text at most 200,000; a search query at most 200; at most 50 search results and 8 in Go to Note; excerpts 160 characters. Each limit is enforced identically for people and agents.
- **Names.** Titles and notebook names are matched ignoring capitals and outer spaces. Titles cannot contain `[`, `]`, `|`, `#` or `^`.
- **Safety.** Raw HTML in a note is never interpreted. Links and tags inside code are text.
- **Content.** Notes are text only.
- **No sideways overflow.** At every supported width, down to 360 by 420, the page never scrolls or scales sideways, whatever a note contains, and pinch zoom stays available. Long unbroken text (a long word, path, URL or link label) wraps within its box wherever it must; a title in a row, a tag or a notebook name is cut with an ellipsis, and the whole text is in the note; a code block or table wider than the screen scrolls sideways inside its own box and does not move the page; Write wraps every line. See [Long content stays inside its box](decisions/012-long-content-stays-inside-its-box.md).

## Out of Scope

- Folders or nesting, import and export, attachments and images, note templates, version history, and sharing.
- Moving or copying a note between notebooks, and links between notebooks.
- Agents renaming, deleting or bookmarking notes, or managing notebooks.
- Real-time co-editing, and merging edits made in two places.

## Open questions

- Should a deleted note go to a Recently Deleted place, or should Delete offer Undo? Today there is neither. See [Known limits](designs/002-notebooks-window.md#known-limits-and-decisions-needed).
- Should a note be movable or copyable to another notebook, and should a link be able to name a note in another notebook?
- Should agents be able to rename, delete or bookmark notes, or manage notebooks? See [Agent notes](designs/001-agent-notes.md).
- When a person and an agent change the same note, the window asks (Keep Mine or Use Theirs). Should it instead merge, or show the two versions side by side? See [Agent notes](designs/001-agent-notes.md).
- Should New Note take its title from the first heading the person writes, instead of staying `Untitled` until renamed?
- Should text from a note deleted somewhere else be rescued as it is now (Save as New Note or Discard), or should deleting something that is open be refused?
- Should following `[[Title#Heading]]` scroll to the heading? The prototype opens the note at the top.
- Should Today's Note start from a template (for example a heading and a task)?
- Is 0.8 seconds the right autosave delay, and should the window also show when the note last saved? See [Known limits](designs/002-notebooks-window.md#known-limits-and-decisions-needed).
- Should tags nest in the sidebar (`#project/launch` under `project`)?
- Should search understand tags, phrases or links (`tag:`, `"exact phrase"`), or stay plain text?
- Should the Library show notes nobody links to (orphans) or links to notes that do not exist, since both are visible in the graph?
- Should the graph be usable at all widths, and should it show tags or only links? See [Known limits](designs/002-notebooks-window.md#known-limits-and-decisions-needed).
- Should a note's title be editable in place, instead of through Rename? See [Known limits](designs/002-notebooks-window.md#known-limits-and-decisions-needed).
- Should the Read view show a link's heading target (`[[Title#Heading]]`) differently from a plain link?
- Are the limits in the Non-functional requirements right for real notes?
