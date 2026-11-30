---
type: story
importance: "Must have"
---

# Write a note as an agent

As an agent, I want to create or update a note, so that I can record what I learned where the person will find it.

## Acceptance criteria

- `write_note` takes a title, a body, an optional notebook and an optional `append`.
- A title that no note has makes the note; an existing title (any capitals) replaces the text, or with `append` adds the body after a blank line (none when the note is empty).
- The result says which notebook and whether the note was `created`.
- A blank title, a title over 120 characters or with `[ ] | # ^`, a body over 200,000 characters, an append that would pass it, or an unknown notebook is refused with one sentence and changes nothing; a notebook is never created.
- A window that has the note open follows the change.
- Agents give notes no bookmark and cannot rename or delete them.

## Related

- Design: [Agent notes](../designs/001-agent-notes.md) (API proposal)
- Decision: [Agents read and write notes, but do not restructure them](../decisions/005-agents-read-and-write-but-do-not-restructure.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
