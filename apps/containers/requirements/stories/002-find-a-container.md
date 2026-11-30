---
type: story
importance: "Should have"
---

# Find a container

As a person with many containers, I want to narrow the list by typing part of a name or image, so that I reach one container without scrolling.

## Acceptance criteria

- A search field above the list filters by container name or image, ignoring case.
- Filtering works inside a stack as well as in All Containers.
- When nothing matches, the list says which text matched nothing.
- Clearing the field restores the list. The open container stays open while it still matches.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Sidebar, list and inspector, collapsing to a stack](../decisions/005-sidebar-list-inspector-that-collapses.md)
