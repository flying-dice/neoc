---
type: decision
decided_on: 2026-11-30
---

# Filters belong to the window

Search is cleared when the person switches between Traces and Logs. The Failed filter, the log level and the Written By choice stay until changed. Showing a trace from a log clears whichever filter would hide it.

## Rationale

Search text is a question about one list, so carrying it into the other would hide things for no reason. Level and writer are a standing preference about how noisy to be. Jumping to a trace must never land on an empty detail because a filter hides it.

## Related

- Story: [Find a trace](../stories/002-find-a-trace.md)
- Story: [Filter logs by level and writer](../stories/009-filter-logs-by-level-and-writer.md)
- Story: [Jump from a log to its trace](../stories/011-jump-from-a-log-to-its-trace.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
