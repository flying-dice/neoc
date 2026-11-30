---
type: story
importance: "Must have"
---

# Raise an issue as an agent

As an agent that notices work to be done, I want to add an issue to a project, so that the person sees it on their board.

## Acceptance criteria

- add_issue needs a project and a title, and takes an optional description, type (task, bug or story) and priority (low, medium or high).
- The issue always starts in To Do, and the result gives its key, title and status.
- Failures are plain sentences: "An issue needs a title.", "A type is task, bug or story.", "A priority is low, medium or high.", and the unknown-project sentence.
- The same limits as the window apply, and a refused add changes nothing.

## Related

- Design: [Agent projects](../designs/001-agent-projects.md)
- Decision: [Agents raise and move issues and write pages](../decisions/003-agents-raise-and-move-issues-and-write-pages.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
