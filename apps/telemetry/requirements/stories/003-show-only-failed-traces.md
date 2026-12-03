---
type: story
importance: "Must have"
---

# Show only failed traces

As an operator, I want to hide traces that succeeded, so that failures are all I scan.

## Acceptance criteria

- A control with All and Failed keeps, on Failed, only traces with at least one failed step.
- Failed and search combine: both must match.
- The header says "X of N Traces" while Failed is on.
- Failed stays on when the person switches to Logs and back.

## Related

- Design: [Telemetry window](../designs/002-telemetry-window.md)
- Decision: [A failure is said in words, counted, and coloured red](../decisions/004-a-failure-is-said-in-words-and-counted.md)
- Decision: [Filters belong to the window](../decisions/007-filters-belong-to-the-window.md)
