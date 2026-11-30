---
type: story
importance: "Must have"
---

# Create a project

As a person with a new piece of work, I want to start a project with a name and a short key, so that its issues and pages live together.

## Acceptance criteria

- New Project opens a form with Name and Key, and shows the colour the project will get.
- The key is suggested from the name until I type my own. Whatever I type in Key is upper-cased and stops at five characters.
- Add is unavailable until the name is filled and within 60 characters, and the key is two to five letters or digits with a letter first.
- A name over 60 characters says: "A name is at most 60 characters." A bad key says: "A key is two to five letters or digits, a letter first, like WEB." A key in use says: "Another project has the key WEB." Each is one sentence under the form and the form stays open.
- Adding closes the form and opens the new project on its Board.
- The colour comes from a fixed rotation (blue, purple, orange, green, pink, teal, indigo, red) and is never chosen.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Colour is assigned, not chosen](../decisions/001-colour-is-assigned-not-chosen.md)
- Decision: [Issue keys are permanent and never reused](../decisions/002-issue-keys-are-permanent-and-never-reused.md)
