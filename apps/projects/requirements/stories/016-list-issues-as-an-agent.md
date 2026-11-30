---
type: story
importance: "Must have"
---

# List issues as an agent

As an agent working with the person's projects, I want to read issues, optionally for one project or one status, so that I can see what needs doing.

## Acceptance criteria

- list_issues takes an optional project and an optional status (todo, doing or done) and returns issues with key, title, description, type, priority and status, with the projects they belong to.
- A project is found by name or key, ignoring case and spaces at the ends.
- An unknown project fails with "There is no project called X." An unknown status fails with "A status is todo, doing or done."
- If two projects share a name the operation says so and asks for the key, and never guesses.
- It changes nothing.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
