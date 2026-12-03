---
type: story
importance: "Must have"
---

# Find a note

As a person using VOS, I want to search the notebook, so that I can find a note by what is in it.

## Acceptance criteria

- The search field filters as the person types and searches the whole open notebook, whatever tag is chosen.
- It matches titles and text, ignoring capitals, as plain text: `%`, `_` and `[` mean themselves.
- Title matches come first, then the most recently changed; at most 50 notes are shown.
- Each result shows the line that matched, or the excerpt when only the title matched.
- A query is cut at 200 characters; a blank query shows the list again.
- With no match the list says `Nothing Found` and names the notebook and the text searched.
- A long search term is kept whole: the field shows one line with the end of the term in view, and the message under an empty result wraps within the screen.

## Related

- Design: [Notebooks window](../designs/002-notebooks-window.md)
- Design: [Agent notes](../designs/001-agent-notes.md) (API proposal)
- Decision: [Long content stays inside its box](../decisions/012-long-content-stays-inside-its-box.md)
