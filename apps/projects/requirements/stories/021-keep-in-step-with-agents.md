---
type: story
importance: "Must have"
---

# See agents' changes arrive

As a person with a project open, I want to see what an agent changed without reloading, so that I am never working from stale information.

## Acceptance criteria

- When an agent adds, moves or writes, an open window shows the change without action.
- A page I am editing is never overwritten: the editor tells me an agent changed it and offers Save, which replaces its version with mine.
- An issue or page open in a detail that is deleted elsewhere closes back to its list.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [An agent never overwrites what is being edited](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
