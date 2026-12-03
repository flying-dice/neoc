---
type: story
importance: "Should have"
---

# Generate sample traces

As someone learning Telemetry, I want to make a harmless call that gets recorded, so that I can see what a trace looks like.

## Acceptance criteria

- Try It offers Probe (answers), Failing Probe (the backend raises) and Render Error (answers, then breaks the page on purpose).
- Only one probe runs at a time; the others say so and are unavailable meanwhile.
- When a probe finishes, its row shows the result and a Show Trace link; the trace is listed under Traces.
- Render Error asks first and says how to recover.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Ask before a probe breaks the page](../decisions/009-ask-before-breaking-the-page.md)
