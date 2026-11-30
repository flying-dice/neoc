---
type: story
importance: "Must have"
---

# Read a trace’s logs

As a developer, I want the log lines written during a call beside its timeline, so that I can read what the code said.

## Acceptance criteria

- A Logs section lists the trace’s logs oldest first, each with severity, message, layer and time to the millisecond.
- When there are none, the section says "Nothing was logged in this trace."
- Choosing a log opens its details, including the step it was written in, and marks that step in the timeline; choosing it again closes it.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
