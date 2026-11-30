---
type: story
importance: "Must have"
---

# Move an issue as an agent

As an agent that has done some work, I want to change an issue's status, so that the board reflects it.

## Acceptance criteria

- move_issue takes an issue key (case-insensitive) and a status, and returns the issue.
- An unknown key fails with "There is no issue called X." and a bad status with "A status is todo, doing or done."
- Only the status changes.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
