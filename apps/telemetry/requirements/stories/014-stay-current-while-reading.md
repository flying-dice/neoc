---
type: story
importance: "Must have"
---

# Stay current while reading

As a developer, I want new calls to appear without reloading, so that I can watch an action as I repeat it.

## Acceptance criteria

- While the window is visible it refreshes what is listed every few seconds.
- A refresh keeps the person’s search, filters, selection and opened details.
- An older read never replaces a newer one.
- If the open trace is no longer kept, its last copy stays on screen with a note saying so; if the open log is no longer kept, the detail says so.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Refresh quietly while the window is visible](../decisions/010-refresh-quietly-while-visible.md)
- Decision: [Telemetry is kept in memory on the host](../decisions/003-telemetry-is-kept-in-memory-on-the-host.md)
