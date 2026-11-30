---
type: story
importance: "Should have"
---

# Know how long data is kept

As a developer, I want to know that the record is temporary, so that I do not rely on it for history.

## Acceptance criteria

- The Traces footer reads "Kept on this host, in memory, until it restarts."
- A trace or log the host no longer keeps says so in its detail.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Telemetry is kept in memory on the host](../decisions/003-telemetry-is-kept-in-memory-on-the-host.md)
