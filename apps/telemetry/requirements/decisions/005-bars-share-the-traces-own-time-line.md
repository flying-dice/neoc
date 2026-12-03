---
type: decision
decided_on: 2026-11-30
---

# Bars share the trace’s own time line

In a trace’s timeline every bar is placed on one scale that starts when the trace starts and ends when it ends. Scales are not shared between traces.

## Rationale

A person asks "where did the time go in this call?", which a shared scale inside the trace answers. A scale shared across traces would make a 20 ms call a sliver next to a 2 s one and tell the reader nothing about either.

## Related

- Story: [Read a trace’s timeline](../stories/004-read-a-traces-timeline.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
