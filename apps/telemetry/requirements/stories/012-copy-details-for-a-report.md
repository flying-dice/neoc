---
type: story
importance: "Should have"
---

# Copy details for a report

As a developer, I want to copy a trace or log as structured text, so that I can paste it into a report or to an assistant.

## Acceptance criteria

- Copy Details copies one JSON document: for a trace, all steps in timeline order with depth, timing and attributes, then its logs oldest first; for a log, the log, its step and its trace.
- The window shows "Copied" with a check for a few seconds.
- If the clipboard refuses, the window says "The clipboard did not take it: this window may not write to it.", offers Try Again, and does not show Copied; the message goes away when the person opens anything else.
- If the trace cannot be read again, it copies what the window already had and says so.
- Copy Details is unavailable until the trace has loaded.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Copy Details copies JSON and says what it did](../decisions/008-copy-details-is-json.md)
