---
type: story
importance: "Must have"
---

# Find a trace

As a developer, I want to search traces by call or app, so that I can reach the one I am debugging.

## Acceptance criteria

- Typing in the search field keeps only traces whose root call name or app contains the text, ignoring case.
- When nothing matches, the list says "No Matching Traces".
- Clearing the field restores the list.
- Search is cleared when the person switches to Logs.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Filters belong to the window](../decisions/007-filters-belong-to-the-window.md)
