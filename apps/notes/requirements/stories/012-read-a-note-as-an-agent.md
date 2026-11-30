---
type: story
importance: "Must have"
---

# Read a note as an agent

As an agent working for the person, I want to read a whole note by id, so that I can use what it says.

## Acceptance criteria

- The result has the id, title, folder name, whole text, pinned and edited time.
- A missing or deleted note fails with "There is no such note."
- The operation changes nothing.

## Related

- Design: [Agent notes](../designs/001-agent-notes.md)
- Decision: [Agents read, create and add, nothing more](../decisions/005-agents-read-create-and-add-nothing-more.md)
