---
type: design
---

# Agent notes

## API proposal

A proposal for the surface agents use. Four public operations: three read, one write. The window's own operations are private. The semantics below are the ones the Swift prototype's engine implements and the [self-test](002-notebooks-window.md#verify) asserts (the `agent*` functions in [prototype/Notebooks.swift](../prototype/Notebooks.swift)); the wire format is not decided here.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `NoteSummary` | public | `title: string`, `excerpt: string` (up to 160 characters, Markdown marks removed; in search results the matching line), `tags: string[]` (lower-case, without `#`) |
| `Note` | public | `title: string` (as stored), `notebook: string`, `body: string` (Markdown), `linkedFrom: string[]` (titles of notes in the notebook that link to it) |
| `StoredNote` | private | an id the window uses, `title`, `body`, `bookmarked`, `changed` |
| `Notebook` | private | an id, `name`, its notes |

Agents name a notebook and a note by **name and title**, ignoring capitals. They never see ids, bookmarks or times.

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_notes` | public | `{ notebook?, tag? }` | `{ notebook, notes: NoteSummary[], notebooks: string[] }`, newest first | no |
| `read_note` | public | `{ title, notebook? }` | `Note` | no |
| `write_note` | public | `{ title, body, notebook?, append? }` | `{ notebook, created: boolean }` | yes |
| `search_notes` | public | `{ query, notebook? }` | `{ notebook, notes: NoteSummary[] }`, at most 50 | no |
| `_library`, `_read`, `_create`, `_follow`, `_save`, `_rename`, `_pin`, `_remove`, `_search`, `_add_notebook`, `_remove_notebook` | private | by note or notebook id | what the window needs | yes (except `_library`, `_read`, `_search`) |

`notebook` is optional everywhere; when it is left out the **first** notebook is used. Private operations are refused for agents; only the window may call them.

### Events

| Event | Visibility | Meaning |
| --- | --- | --- |
| `notebooks_changed` | private | Sent to open windows after any change, so they reload. An open window keeps unsaved text and warns instead of overwriting it ([Recover from a failure](../stories/016-recover-from-a-failure.md)). |

Agents receive no events.

### Examples (proposals)

```json
// list_notes { "tag": "#project" }
{ "notebook": "Projects",
  "notes": [ { "title": "Launch plan", "excerpt": "Ship the notebooks beta by 16 December. Owner: Sam.", "tags": ["project", "launch"] },
             { "title": "Meeting notes", "excerpt": "Tuesday’s sync. Freeze on the 9th; docs by the 12th.", "tags": ["meetings", "project"] } ],
  "notebooks": ["Projects", "Journal", "Recipes"] }

// read_note { "title": "launch PLAN" }
{ "title": "Launch plan", "notebook": "Projects", "body": "# Launch plan\nShip the notebooks beta by **16 December**…",
  "linkedFrom": ["2026-11-30", "Glossary", "Home", "Meeting notes"] }

// write_note { "title": "Agent note", "body": "# Agent note\nHello" }
{ "notebook": "Projects", "created": true }

// write_note { "title": "agent NOTE", "body": "More", "append": true }
{ "notebook": "Projects", "created": false }      // text is now "# Agent note\nHello\n\nMore"

// search_notes { "query": "no new features" }
{ "notebook": "Projects", "notes": [ { "title": "Launch plan", "excerpt": "Keep the scope small. No new features after freeze.", "tags": ["project", "launch"] } ] }
// the excerpt is the first line that matched, cut at 160 characters; when only the title matched, the note's own excerpt

// errors are plain sentences
"There is no notebook called Nope."
"There is no note called Nope in Projects."
"A note needs a title."
"A title can’t have [ ] | # or ^ in it."
"Use 120 characters or fewer."
"A note is at most 200,000 characters."
```

### Edge cases

- `list_notes` sorts by last change only. It does **not** put bookmarked notes first (that is a window view) and returns no times.
- `list_notes` with a tag nobody carries is an empty list, not an error. A leading `#` and capitals in `tag` are ignored.
- `read_note` returns the title as stored (`Launch plan`), whatever capitals were asked for. `linkedFrom` is in title order and counts links written `[[T]]`, `[[T|text]]` and `[[T#Heading]]`, never links inside code, and never another notebook's notes.
- `write_note` with a title no note has creates the note; an empty body creates an empty note. With a title a note has (any capitals), it **replaces** the text; with `append: true` it adds the body after a blank line (one or two newlines, so there is never more than one blank line), or just the body when the note is empty, and appending an empty body changes nothing.
- `write_note` refuses, with one sentence and no change: a blank title, a title over 120 characters or containing `[`, `]`, `|`, `#` or `^`, a body over 200,000 characters, an append that would pass it, an unknown notebook. It never creates a notebook.
- `write_note` trims the title's outer spaces. The note's last-changed time is set by the app, not the agent.
- `search_notes` returns each note's matching line as its excerpt, never the `# Title` heading when the title is the only match, cut at 160 characters. It is a plain, case-insensitive text match on title and text (`%`, `_` and `[` mean themselves); title matches come first, then newest; a blank query returns an empty list; the query is cut at 200 characters.
- Two concurrent writers: the last write wins ([open question](../index.md#open-questions)).
- Agents cannot delete or rename a note, bookmark it, or create, rename or delete a notebook ([decision](../decisions/005-agents-read-and-write-but-do-not-restructure.md)).

### Rationale

Listing is small so an agent can scan it; reading is by title so it fetches only what it needs; search finds a note by what it says. One write operation covers creating, replacing and appending because an agent usually wants to add to a note without first checking whether it exists. Naming things by title, not by id, matches how links, the switcher and the person already name notes ([Titles name notes](../decisions/009-titles-name-notes.md)). Agent access stops short of restructuring so that nothing an agent does can break a person's links ([decision](../decisions/005-agents-read-and-write-but-do-not-restructure.md)).

## Related

- Story: [List notes as an agent](../stories/017-list-notes-as-an-agent.md)
- Story: [Read a note as an agent](../stories/018-read-a-note-as-an-agent.md)
- Story: [Write a note as an agent](../stories/019-write-a-note-as-an-agent.md)
- Story: [Search notes as an agent](../stories/020-search-notes-as-an-agent.md)
- Decision: [Agents read and write notes, but do not restructure them](../decisions/005-agents-read-and-write-but-do-not-restructure.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
