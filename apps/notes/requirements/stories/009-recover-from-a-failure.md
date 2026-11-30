---
type: story
importance: "Must have"
---

# Recover from a failure

As a person using VOS, I want to be told when something did not work and keep what I typed, so that a bad moment never loses a note.

## Acceptance criteria

- When saving fails, a message says so and that the text is still there; the typed text stays in the note and Try Saving Again saves it.
- While a save has failed, leaving the note (choosing another note or place, going back, starting a note, deleting) is refused and the note stays open with its text; Try Saving Again sits inside the message.
- The next successful save clears the message.
- While typed text is unsaved, a refresh of the notes (for example after an agent changed one) never replaces it.
- When the notes cannot be loaded, the window says so once, with a Try Again button, whatever the width.
- A message is shown once and in one place: beside what it is about.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [Save as you type](../decisions/002-save-as-you-type.md)
