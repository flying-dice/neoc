---
type: design
---

# Agent projects

## API proposal

A proposal for the surface agents use to work in the same projects the person sees. Six public operations: three read issues and pages, three write (raise an issue, move an issue, write a page). Nothing here deletes. The window's own operations are private. Everything is a proposal: the names and shapes are the product's intent, and the behaviours below are what the stories and decisions ask for.

Who may do what is [a decision](../decisions/003-agents-raise-and-move-issues-and-write-pages.md). Limits are the same as the window's ([decision](../decisions/010-limits-apply-the-same-to-everyone.md)).

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `ProjectRef` | public | `key: string`, `name: string` |
| `Issue` | public | `key: string` (project key and number, like `WEB-12`), `title: string`, `description: string` (empty when none), `type: "task" \| "bug" \| "story"`, `priority: "low" \| "medium" \| "high"`, `status: "todo" \| "doing" \| "done"` |
| `PageSummary` | public | `title: string`, `parent: string` (the parent page's title, empty for a top page), `updated: string` (ISO 8601, UTC) |
| `Page` | public | `project: string`, `title: string`, `parent: string`, `body: string`, `updated: string` |
| `WriteResult` | public | `project: string` (its name), `title: string`, `created: boolean` |
| `StoredProject` | private | `key`, `name`, `colour` (one of eight roles), `nextIssue` (a counter that only goes up), `issues`, `pages` |
| `StoredIssue` | private | `number`, `title`, `description`, `type`, `priority`, `status`, `updated` |
| `StoredPage` | private | `id`, `parent` (an id or none), `title`, `body`, `updated` |

A project is named in a request by its name or its key, ignoring case and spaces at either end. Statuses are `todo`, `doing` and `done` in the API and To Do, In Progress and Done on screen.

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_issues` | public | `{ project?, status? }` | `{ issues: Issue[], projects: ProjectRef[] }`, by project then by number | no |
| `add_issue` | public | `{ project, title, description?, type?, priority? }` | `{ key, title, status }`; status is always `todo` | yes |
| `move_issue` | public | `{ key, status }` | `Issue` | yes |
| `list_pages` | public | `{ project }` | `{ pages: PageSummary[] }`, in tree order | no |
| `read_page` | public | `{ project, title }` | `Page` | no |
| `write_page` | public | `{ project, title, body, under? }` | `WriteResult` | yes |
| `_projects` | private | none | `StoredProject[]` | no |
| `_add_project` | private | `{ name, key }` (the colour is assigned) | `StoredProject[]` | yes |
| `_delete_project` | private | `{ key }` (its issues and pages go with it) | `StoredProject[]` | yes |
| `_add_issue` | private | `{ project, title }` (a medium task in To Do) | `StoredProject[]` | yes |
| `_update_issue` | private | `{ key, title?, description?, type?, priority?, status? }`, only the fields given are written | `StoredProject[]` | yes |
| `_delete_issue` | private | `{ key }` | `StoredProject[]` | yes |
| `_add_page` | private | `{ project, title, parent? }` | `StoredProject[]` | yes |
| `_save_page` | private | `{ project, id, title, body }` | `StoredProject[]` | yes |
| `_delete_page` | private | `{ project, id }` (the pages under it go with it) | `StoredProject[]` | yes |

### Events

| Event | Visibility | Carries | When |
| --- | --- | --- | --- |
| `projects.changed` | private | `{ project: key, what: "issue" \| "page" \| "project" }` | After any write above, by the person or an agent. Open windows refresh and, if the page being edited was the one written, tell the person instead of replacing their text ([decision](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)). |

No event is public: an agent reads when it wants to know.

### Examples (proposals)

```json
// list_issues { "project": "web", "status": "doing" }
{ "issues": [ { "key": "WEB-4", "title": "Move the blog to the new template", "description": "Keep old URLs working.", "type": "story", "priority": "high", "status": "doing" } ],
  "projects": [ { "key": "WEB", "name": "Website" } ] }

// add_issue { "project": "Website", "title": "Fix the footer links", "type": "bug", "priority": "high" }
{ "key": "WEB-8", "title": "Fix the footer links", "status": "todo" }

// move_issue { "key": "web-8", "status": "doing" }
{ "key": "WEB-8", "title": "Fix the footer links", "description": "", "type": "bug", "priority": "high", "status": "doing" }

// list_pages { "project": "WEB" }
{ "pages": [ { "title": "Design", "parent": "", "updated": "2026-11-30T09:12:00Z" },
             { "title": "Colours", "parent": "Design", "updated": "2026-11-30T07:30:00Z" } ] }

// write_page { "project": "WEB", "title": "Spacing", "body": "Use multiples of four.", "under": "Design" }
{ "project": "Website", "title": "Spacing", "created": true }

// write_page { "project": "WEB", "title": "spacing", "body": "Use multiples of eight." }   the title matches, so the body is replaced
{ "project": "Website", "title": "Spacing", "created": false }
```

Failures are plain sentences, not codes:

| Operation | Condition | Sentence |
| --- | --- | --- |
| Any, by project | No project has that name or key | `There is no project called X.` |
| Any, by project | Two projects share the name | `More than one project is called X. Use its key.` |
| `list_issues`, `move_issue` | Status is not one of the three | `A status is todo, doing or done.` |
| `add_issue` | Blank title | `An issue needs a title.` |
| `add_issue` | Type is not task, bug or story | `A type is task, bug or story.` |
| `add_issue` | Priority is not low, medium or high | `A priority is low, medium or high.` |
| `add_issue` | Title over 200, description over 5,000 | `A title is at most 200 characters.` / `A description is at most 5,000 characters.` |
| `move_issue` | No such issue | `There is no issue called X.` |
| `read_page`, `write_page` (under) | No such page | `There is no page called X in Website.` |
| `read_page`, `write_page` | Two pages share the title | `More than one page is called X in Website.` |
| `write_page` | Blank title; title over 120; body over 20,000 | `A page needs a title.` / `A title is at most 120 characters.` / `A page is at most 20,000 characters.` |

The order of checks is project, then title, then type, then priority, then limits, so the first problem found is the one reported.

### Edge cases

- Every write is all or nothing: a refused request changes nothing.
- `add_issue` always puts the issue in To Do, and its number is the project's next one, never one used before ([decision](../decisions/002-issue-keys-are-permanent-and-never-reused.md)).
- `move_issue` changes only the status and moves the issue's updated time; the other fields are untouched.
- `write_page` matches the title ignoring case and spaces at the ends. When a page matches, only its body is replaced: `under` is ignored and the page is neither renamed nor moved, and `created` is `false` so the agent can tell it replaced something. When none matches, the page is created under the named parent, or at the top when `under` is omitted.
- Card order, the tree order of pages and the numbering of issues are the window's rules, so an agent sees the same order the person does.
- Agents cannot create or delete projects, change an issue beyond its status, set a status at creation, or delete anything. Private operations are refused for agents.

### Rationale

- Names and keys let an agent work from what it can see in conversation, without ids.
- Returning `created` makes an upsert honest: an agent learns whether it made a page or replaced one.
- Refusing to guess between two projects or two pages with one name is safer than writing into the wrong one, and the sentence says what to do next.
- Delete is left to the person because it is the one thing that cannot be taken back.

### What the prototype proves

The prototype's engine in [prototype/Projects.swift](../prototype/Projects.swift) implements these six operations as engine functions, and its `--selftest` checks them (41 of its 199 checks, tagged 016 to 021): the filters, trimming and case rules, every sentence in the failure table (the order in which problems are checked is tested only for project before title), the defaults, that a refused add changes nothing, the `created` flag, and that `under` does not move an existing page. It does not test a real transport, a real host, concurrent writers or the `projects.changed` event beyond the window's reaction to it (story 021). The prototype counts time in minutes, so the ISO 8601 `updated` field is a proposal that the prototype does not exercise.

## Related

- Story: [List issues as an agent](../stories/016-list-issues-as-an-agent.md)
- Story: [Raise an issue as an agent](../stories/017-raise-an-issue-as-an-agent.md)
- Story: [Move an issue as an agent](../stories/018-move-an-issue-as-an-agent.md)
- Story: [Read pages as an agent](../stories/019-read-pages-as-an-agent.md)
- Story: [Write a page as an agent](../stories/020-write-a-page-as-an-agent.md)
- Story: [See agents' changes arrive](../stories/021-keep-in-step-with-agents.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [An agent never overwrites what is being edited](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
