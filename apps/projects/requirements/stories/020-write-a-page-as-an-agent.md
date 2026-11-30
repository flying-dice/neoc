---
type: story
importance: "Must have"
---

# Write a page as an agent

As an agent that has something to record, I want to create a page or replace one, so that the person can read it beside the project.

## Acceptance criteria

- write_page takes a project, a title and a body, and optionally the title of a page to put a new page under.
- If no page has that title it creates one, under the named parent when given, and says created is true. If one does, its body is replaced and created is false.
- A parent that does not exist, an unknown project and a blank title each fail in one sentence.
- The page limits apply.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [An agent never overwrites what is being edited](../decisions/008-an-agent-never-overwrites-what-is-being-edited.md)
