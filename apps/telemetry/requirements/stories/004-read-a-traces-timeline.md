---
type: story
importance: "Must have"
---

# Read a trace’s timeline

As a developer, I want to see a call’s steps laid out in time, so that I can tell where the time went and which step failed.

## Acceptance criteria

- Opening a trace shows its name, app, duration, step count, start time and full trace ID.
- When it has failures, a red line reads "Something in this trace failed." for one and "N things in this trace failed." for more, and a second line names the deepest failed step and its error.
- The Timeline lists every step, parents before their children, siblings by start time, indented by depth.
- Each step shows its name, its layer, its duration, and a bar placed on one scale that runs from the trace’s start to its end; the scale’s two ends are labelled.
- A failed step is named in red with a glyph, and its bar is outlined red.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [A failure is said in words, counted, and coloured red](../decisions/004-a-failure-is-said-in-words-and-counted.md)
- Decision: [Bars share the trace’s own time line](../decisions/005-bars-share-the-traces-own-time-line.md)
