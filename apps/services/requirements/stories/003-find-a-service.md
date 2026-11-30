---
type: story
importance: "Must have"
---

# Find a service

As a person with many services, I want to search by name or description, so that I can find one without scrolling.

## Acceptance criteria

- Typing in the search field narrows the current filter to services whose name or description contains the text, ignoring case.
- Clearing the field, or entering only spaces, brings back the whole list.
- With no match the list says “No matching services” and names the search text so a typo is visible.
- Searching never changes the counts in the sidebar.

## Related

- Design: [Services window](../designs/002-services-window.md)
