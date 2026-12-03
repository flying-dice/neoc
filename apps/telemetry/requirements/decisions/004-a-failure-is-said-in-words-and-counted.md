---
type: decision
decided_on: 2026-11-30
---

# A failure is said in words, counted, and coloured red

A trace that has a failure says so in words on its row ("3 failed") and at the top of its detail ("3 things in this trace failed.", then the failed step and its error); the failed step is named red with a glyph. Colour is never the only signal.

## Rationale

Red alone fails people who cannot tell red from other colours and cannot be read aloud by a screen reader. A count tells the reader how much to look for before they scroll the timeline.

## Related

- Story: [Show only failed traces](../stories/003-show-only-failed-traces.md)
- Story: [Read a trace’s timeline](../stories/004-read-a-traces-timeline.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
