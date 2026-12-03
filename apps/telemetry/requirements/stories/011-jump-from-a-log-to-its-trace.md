---
type: story
importance: "Must have"
---

# Jump from a log to its trace

As a developer, I want to open the trace a log was written in, so that I can see what led to it.

## Acceptance criteria

- A log written inside a call has a Show Trace button that opens that trace in Traces with the log’s step selected.
- If the Failed filter or a search would hide the trace, it is cleared so the trace is listed.
- A log written outside any call says it has no trace, and Show Trace is unavailable.
- If the host no longer keeps the trace, the window says so and stays where it was.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Filters belong to the window](../decisions/007-filters-belong-to-the-window.md)
