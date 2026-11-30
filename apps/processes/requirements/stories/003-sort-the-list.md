---
type: story
importance: "Must have"
---

# Sort the list

As a person looking for the heaviest or a particular program, I want to sort by CPU, memory, PID or name, so that the list answers the question I have.

## Acceptance criteria

- The list can be sorted by CPU (busiest first, the default), Memory (largest first), PID (lowest first) or Name (A to Z, ignoring case).
- The chosen sort is marked in the menu.
- Processes that tie on the sort key are ordered by lower PID, so rows do not jump between readings.
- Sorting never changes which process is chosen.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Busiest first, ties by lower PID](../decisions/007-busiest-first-ties-by-lower-pid.md)
- Decision: [Start every window the same way](../decisions/008-start-every-window-the-same-way.md)
