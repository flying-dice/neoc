---
type: decision
decided_on: 2026-11-30
---

# Busiest first, ties by lower PID

The default order is CPU, busiest first. Processes that tie are ordered by lower PID.

## Rationale

The brief asks to see what is keeping the machine busy first. A stable tie-break stops rows swapping places between readings, which would make a target move as it is chosen.

## Related

- Story: [See what is running](../stories/001-see-whats-running.md)
- Story: [Sort the list](../stories/003-sort-the-list.md)
- Design: [Processes window](../designs/001-processes-window.md)
