---
type: story
importance: "Must have"
---

# Add an issue

As a person who has just thought of a task, I want to add an issue by typing its title, so that I capture it without filling in a form.

## Acceptance criteria

- The Board and the Issues tab each have a "New Issue" field with the placeholder "Fix the footer links".
- Return, or Add, creates a medium-priority task in To Do with the next key (WEB-8 after WEB-7) and clears the field.
- A blank title adds nothing. A title over 200 characters is refused with "A title is at most 200 characters." and the typed text stays in the field.
- A key that was used is never used again, even after that issue is deleted.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
- Decision: [Limits apply the same to everyone](../decisions/010-limits-apply-the-same-to-everyone.md)
