---
type: story
importance: "Must have"
---

# Write a note

As a person using VOS, I want to write Markdown and trust it is kept, so that I can think in a note without managing saves.

## Acceptance criteria

- New Note makes a note called `Untitled`, then `Untitled 2`, `Untitled 3`, and opens it in Write with a hint about `[[links]]` and `#tags`.
- Write shows the note's Markdown in a monospaced text area; a footer shows `Saved`, `Edited` or `Saving…`, the line count and the character count.
- Text is saved about 0.8 seconds after typing stops, and when the person leaves the note, switches to Read, or changes notebook.
- A note holds at most 200,000 characters; past that the footer shows the count against the limit, a message says why, and nothing is saved.
- A note whose text is empty opens in Write; a note with text opens in Read.
- A new note appears in the list at once, and any search is cleared so it is not hidden.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Save automatically and never lose typing](../decisions/004-save-automatically.md)
- Decision: [Read and Write are two modes of one note](../decisions/007-read-and-write-are-two-modes.md)
