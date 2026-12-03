---
type: story
importance: "Should have"
---

# Go to a note by name

As a person using VOS, I want to jump to a note by typing part of its title, so that I can move around without the list.

## Acceptance criteria

- Go to Note opens from ⌘O and from the list's More menu, with a field that says `Find or make a note`.
- Matches are scored on titles (exact, then prefix, then contains, then the letters in order); at most 8 are shown, the first marked for Return.
- With nothing typed, the most recently changed notes are shown, at most 8.
- When the typed name is a valid title and no note has it, a last row `Make “name”` creates it and opens it in Write.
- Return opens the marked row; Escape or a tap outside closes without opening anything.
- An empty notebook says so and still offers Make.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Decision: [Titles name notes](../decisions/009-titles-name-notes.md)
