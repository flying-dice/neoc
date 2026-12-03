---
type: decision
decided_on: 2026-11-30
---

# Copy Details copies JSON and says what it did

Copy Details puts one JSON document on the clipboard: for a trace, every span in timeline order with depth, timing and attributes, then its logs oldest first; for a log, the log with its span and trace. The window says Copied, or says why it could not.

## Rationale

The usual next step is pasting into a bug report or to an assistant. JSON keeps depth, timing and attributes that prose would lose. If the trace cannot be read again, copying what the window already has is better than copying nothing, as long as the person is told.

## Related

- Story: [Copy details for a report](../stories/012-copy-details-for-a-report.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
