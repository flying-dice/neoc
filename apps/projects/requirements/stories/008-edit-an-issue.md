---
type: story
importance: "Must have"
---

# Edit an issue

As a person refining an issue, I want to change its title, status, type, priority and description, so that it says what I mean.

## Acceptance criteria

- The detail has Title, Status, Type and Priority (each a pull-down), Description, and when it was last updated.
- The title is saved when I leave the field or press Return. A blank title reverts to the old one. It is at most 200 characters.
- Choosing a status, type or priority saves it at once. Only what changed is written, and the updated time moves only when something changed.
- The description is at most 5,000 characters.
- The key (WEB-12) is shown in the bar and does not change.
- A long title or description wraps wherever it must, a long word or address included, and is never cut or scrolled. The description sits on the white ground, with Title and Details as cards above it.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
- Decision: [Long-form text sits on white, the cards beside it](../decisions/012-long-form-text-sits-on-white.md)
