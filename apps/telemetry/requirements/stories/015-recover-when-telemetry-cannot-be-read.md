---
type: story
importance: "Must have"
---

# Recover when telemetry cannot be read

As anyone using Telemetry, I want to know when it cannot read, and what I can do, so that I do not mistake a failure for an empty system.

## Acceptance criteria

- While the first read runs, the window shows a spinner and "Reading what was recorded".
- If the host refuses and nothing is on screen, the window says "Telemetry Unavailable"; Try Again reads again behind the spinner.
- If a later read fails while data is shown, a red banner with Retry says so and the data stays; a failure of an older read is ignored.
- A failure is never shown as "No Traces Yet".

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Refresh quietly while the window is visible](../decisions/010-refresh-quietly-while-visible.md)
