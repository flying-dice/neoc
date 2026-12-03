---
type: design
---

# Agent todos

## API proposal

A proposal for the surface agents use. Three public operations; list is read-only, add and complete change data. The window's own operations (editing, flagging, deleting, lists) are private and refused to agents ([Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)). The prototype's engine implements these three and the self-test checks every sentence below.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `AgentTodo` | public | `id: integer`, `title: string`, `list: string` (the list's name), `notes: string` (empty when none), `due: string` (`YYYY-MM-DD`, empty when none), `flagged: boolean`, `done: boolean` |
| `AddedTodo` | public | `id: integer`, `list: string` |
| `CompletedTodo` | public | `id: integer`, `title: string`, `done: true` |
| `StoredList` | private | `id`, `name` (unique, at most 60 characters), `color` (one of seven) |
| `StoredTodo` | private | `id`, `list` (a list id), `title`, `notes`, `due`, `flagged`, `done`, `completedAt` (never shown, orders Completed) |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_todos` | public | `{ list?: string, completed?: boolean }` | `{ todos: AgentTodo[] }` | no |
| `add_todo` | public | `{ title: string, list?: string, notes?: string, due?: string, flagged?: boolean }` | `AddedTodo` | yes |
| `complete_todo` | public | `{ id: integer }` | `CompletedTodo` | yes |
| `_board` | private | none | lists and todos | no |
| `_add_list`, `_delete_list` | private | `{ name, color }`, `{ list }` | board | yes |
| `_rename_todo`, `_set_notes`, `_set_due`, `_set_flag` | private | `{ id, ... }` | board | yes |
| `_restore_todo`, `_delete_todo` | private | `{ id }` | board | yes |

Every private change answers with the whole board, so the window redraws from one result.

### Events

| Event | Visibility | When | Who listens |
| --- | --- | --- | --- |
| `todos_changed` | private | After any change succeeds, by an agent or from any window | open windows, which reload ([Follow changes an agent makes](../stories/010-follow-agent-changes.md)) |

### Examples (proposals)

```json
// list_todos { "list": " work " }
{ "todos": [ { "id": 6, "title": "Send the Q4 report", "list": "Work", "notes": "Include the churn chart", "due": "2026-12-03", "flagged": true, "done": false } ] }

// add_todo { "title": "Ring Sam", "list": "reminders", "due": "2026-12-05" }
{ "id": 101, "list": "Reminders" }

// complete_todo { "id": 3 }
{ "id": 3, "title": "Milk", "done": true }

// errors, plain sentences
"There is no list called Nope."   "A todo needs a title."   "A day is written like 2026-06-09."   "There is no such todo."
```

### Edge cases

- `list_todos` with no input returns open todos in the order added. With `completed: true` it returns done todos instead, most recent first, at most 500. A list name matches in any letter case and ignores surrounding spaces; list names are unique ([List names are unique](../decisions/009-list-names-are-unique.md)).
- `add_todo` checks in this order: title, then limits ("A title can have at most 500 characters.", "Notes can have at most 2,000 characters."), then the day, then the list. The first problem is returned; nothing is changed on a refusal. With no lists at all it answers "There are no lists yet."
- A day must exist: `2026-02-31` and `5 Dec` are both refused with the same sentence ([Dates are days, not times](../decisions/003-dates-are-days-not-times.md)). An empty day means none.
- `complete_todo` on a todo that is already done succeeds and changes nothing. There is no un-complete, edit or delete for agents.
- Private operations are refused for agents; only the window may call them.
- Errors are plain sentences, not codes.

### Rationale

Listing is small enough to scan and carries the list name so an agent can place new todos; adding takes one required field so noticing something costs one call; completing is by id so there is no ambiguity between two todos with the same title. See [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md).

## Related

- Story: [List todos as an agent](../stories/011-list-todos-as-an-agent.md)
- Story: [Add a todo as an agent](../stories/012-add-a-todo-as-an-agent.md)
- Story: [Complete a todo as an agent](../stories/013-complete-a-todo-as-an-agent.md)
- Decision: [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)
- Decision: [Dates are days, not times](../decisions/003-dates-are-days-not-times.md)
- Decision: [List names are unique](../decisions/009-list-names-are-unique.md)
