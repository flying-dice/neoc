---
type: story
importance: "Must have"
---

# Find a process

As a person looking for one program, I want to search the list by name or PID, so that I can reach it without scrolling.

## Acceptance criteria

- A name search matches when the process name contains the text, ignoring case.
- A PID search matches when the PID starts with the digits typed.
- A blank search shows the whole list.
- A search with no match shows "No Results" and names the text searched; it is distinct from "No Processes".
- The list order stays as sorted while a search is active.
- A chosen process that the search hides stays shown above the results, so the open process is always in the list.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
