---
type: design
---

# Agent notes

## API proposal

A proposal for the surface agents use. Four public operations: two read, two write. Everything the window does beyond that (pin, move, delete, recover, folders) is private and is refused for agents ([Agents read, create and add, nothing more](../decisions/005-agents-read-create-and-add-nothing-more.md)).

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `NoteSummary` | public | `id: integer`, `title: string` (first non-blank line, at most 120 characters, "New Note" when none), `preview: string` (second non-blank line, "No additional text" when none), `folder: string` (the folder's name), `pinned: boolean`, `edited: string` (UTC, ISO 8601 with milliseconds) |
| `Note` | public | `id: integer`, `title: string`, `folder: string`, `text: string` (the whole note), `pinned: boolean`, `edited: string` |
| `Created` | public | `id: integer`, `folder: string` |
| `Appended` | public | `id: integer`, `title: string` |
| `StoredNote` | private | `id`, `folder` (id), `text`, `pinned`, `edited`, `deleted` (when, or none) |
| `Folder` | private | `id`, `name` (at most 60 characters, unique ignoring case) |

A note has no created date and no stored title: title and preview are read from the text (the first and second non-blank lines, whatever kind of line break the text uses).

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_notes` | public | `{ folder?: string, search?: string }` (search matches notes containing every word, in any order) | `{ notes: NoteSummary[] }`, newest edit first, deleted notes left out | no |
| `read_note` | public | `{ id }` | `Note` | no |
| `create_note` | public | `{ text, folder?: string }` | `Created` | yes |
| `append_to_note` | public | `{ id, text }` | `Appended` | yes |
| `_board` | private | none | folders and notes, for the window | no |
| `_save_note`, `_pin_note`, `_move_note`, `_trash_note`, `_recover_note`, `_purge_note` | private | by note id | the board | yes |
| `_add_folder`, `_delete_folder` | private | by name or id | the board | yes |

### Events

| Event | Visibility | Meaning |
| --- | --- | --- |
| `notes_changed` | public | An agent created or added to a note. Open windows reload the board within 5 seconds; text the person has typed and not saved is kept. |

### Examples (proposals)

```json
// list_notes { "folder": "work", "search": "api" }
{ "notes": [ { "id": 3, "title": "Standup notes", "preview": "Blocked on the API review until Wednesday",
               "folder": "Work", "pinned": true, "edited": "2026-06-09T08:15:00.000Z" } ] }

// read_note { "id": 3 }
{ "id": 3, "title": "Standup notes", "folder": "Work", "text": "Standup notes\nBlocked on the API review…", "pinned": true, "edited": "2026-06-09T08:15:00.000Z" }

// create_note { "text": "Idea\nDo it" }
{ "id": 101, "folder": "Notes" }

// append_to_note { "id": 6, "text": "Dune" }
{ "id": 6, "title": "Book list" }

// failures are plain sentences
"There is no folder called “Nope”."
"There is no such note."
"A note needs some text."
"A note holds 20,000 characters at most."
"A deleted note cannot be changed: recover it first."
"There is nothing to add."
"Search for 100 characters or fewer."
```

### Edge cases

- A folder is given by name, ignoring case and surrounding spaces; notes are given by id.
- `list_notes` leaves out deleted notes; `read_note` reports a deleted note as missing, so an agent cannot read what the person has deleted.
- `append_to_note` joins with one new line, adding none when the note already ends with one. It moves the edited time. It never replaces text. Blank text is refused, as for `create_note`.
- Lengths count characters as a person sees them (a letter with an accent, or an emoji, is one), and invalid text is refused.
- `create_note` with whitespace-only text is refused, although a person can start a blank note (it vanishes when left).
- When a person is typing in the note an agent appends to, the person's next save replaces the whole text, so the agent's line is lost (last save wins; see the open question on the index).
- Private operations are refused for agents; only the window may call them.

### Rationale

Agents are given the smallest set that lets them be useful and cannot do harm: find and read what is there, and leave something new or add to it. Appending is safer than editing in place because it cannot replace the person's writing. Choosing a folder by name rather than id is what an agent can know from `list_notes`.

### Open questions

- Should agents be able to list folders, so they can pass a valid `folder` without guessing?
- Should `create_note` accept a pinned flag?
- Should `list_notes` accept a date range, or return more than the summary?
- Should an agent be able to delete or pin its own notes?

## Related

- Story: [List notes as an agent](../stories/011-list-notes-as-an-agent.md)
- Story: [Read a note as an agent](../stories/012-read-a-note-as-an-agent.md)
- Story: [Create a note as an agent](../stories/013-create-a-note-as-an-agent.md)
- Story: [Add to a note as an agent](../stories/014-add-to-a-note-as-an-agent.md)
- Story: [See what agents change](../stories/010-follow-agent-changes.md)
- Decision: [Agents read, create and add, nothing more](../decisions/005-agents-read-create-and-add-nothing-more.md)
- Decision: [Search covers every folder](../decisions/006-search-covers-every-folder.md)
