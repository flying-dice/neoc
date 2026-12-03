---
type: decision
decided_on: 2026-11-30
---

# Issue keys are permanent and never reused

An issue's key is its project's key and a number that counts up per project (WEB-1, WEB-2). A number is never used again, even after its issue is deleted. A project's key is unique, two to five upper-case letters or digits with a letter first.

## Rationale

Agents and people refer to issues by key in conversation and in other text. Reusing WEB-7 for a different issue would make old references silently wrong.

## Related

- Story: [Create a project](../stories/002-create-a-project.md)
- Story: [Add an issue](../stories/005-add-an-issue.md)
- Story: [Edit an issue](../stories/008-edit-an-issue.md)
- Design: [Projects window](../designs/002-projects-window.md)
