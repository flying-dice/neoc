---
type: decision
decided_on: 2026-11-30
---

# Two ways to end a program, and never silently the stronger one

Terminate asks a program to quit and Force Terminate stops it at once. Both are offered side by side. When Terminate cannot be delivered the person is told and nothing else happens; it is never turned into Force Terminate. Where the system can only stop a program at once, only Force Terminate is offered.

## Rationale

The person chooses between letting a program save its work and being sure it stops. Escalating silently would take that choice away and could lose work.

## Related

- Story: [Ask a program to quit](../stories/007-ask-a-program-to-quit.md)
- Story: [Force a program to stop](../stories/008-force-a-program-to-stop.md)
- Design: [Processes window](../designs/001-processes-window.md)
