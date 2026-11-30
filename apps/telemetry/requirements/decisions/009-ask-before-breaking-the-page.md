---
type: decision
decided_on: 2026-11-30
---

# Ask before a probe breaks the page

The Render Error probe asks first, in an alert that says the page will fail on purpose and how to recover. The other probes do not ask.

## Rationale

It is the one sample that damages what the person is looking at. Everything else under Try It is harmless. Whether the product should keep this probe at all is an open question.

## Related

- Story: [Generate sample traces](../stories/013-generate-sample-traces.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
