---
type: story
importance: "Must have"
---

# Find a note

As a person with many notes, I want to search, so that I can find a note by something I remember writing in it.

## Acceptance criteria

- A search field sits above the list in every place except Recently Deleted.
- A note matches when its text contains every search word, in any order, ignoring case, wherever it is filed; the folder being shown does not narrow the search.
- While searching, the list says "Results from all folders".
- Notes in Recently Deleted are never matched.
- Choosing a folder or starting a note clears the search.
- When nothing matches, the list says "No Results" and repeats what was searched for.
- While searching, each row names its folder.
- A search longer than the field stays on one line and shows its end; the No Results line repeats the whole search and wraps where it must, and the page never scrolls or scales sideways.

## Related

- Design: [Notes window](../designs/002-notes-window.md)
- Decision: [Search covers every folder](../decisions/006-search-covers-every-folder.md)
- Decision: [Long content stays inside its box](../decisions/010-long-content-stays-inside-its-box.md)
