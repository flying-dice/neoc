---
type: story
importance: "Must have"
---

# Browse traces

As a developer or operator, I want to see the calls that were recorded, newest first, so that I can find what just happened.

## Acceptance criteria

- Traces lists recorded traces newest first.
- Each row shows the root call name, the app, the duration, the number of steps (spans), the start time, and the number of failed steps when it is above zero.
- The list header reads "N Traces", or "X of N Traces" while a search or the Failed filter is on.
- At most 100 traces are listed; when there are more, the footer says it shows the newest 100.
- When nothing was recorded the list says "No Traces Yet" and points to Try It.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [Sidebar, list and detail: three columns that collapse to a stack](../decisions/002-three-columns-that-collapse-to-a-stack.md)
