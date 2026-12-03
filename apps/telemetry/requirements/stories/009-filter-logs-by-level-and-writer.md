---
type: story
importance: "Must have"
---

# Filter logs by level and writer

As an operator, I want to hide noise and see only one layer’s output, so that I can focus on warnings and errors.

## Acceptance criteria

- "Show" keeps logs at or above the chosen level (Debug, Info, Warn, Error); the default is Info.
- "Written By" keeps logs from All, Page, Host or Backend.
- Level and Written By combine with search, and the header says how many of all logs are shown.
- Level and Written By stay when the person switches views.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Filters belong to the window](../decisions/007-filters-belong-to-the-window.md)
