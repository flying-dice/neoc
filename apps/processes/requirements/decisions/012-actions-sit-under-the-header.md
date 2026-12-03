---
type: decision
decided_on: 2026-11-30
---

# Put Terminate and Force Terminate under the inspector's header

Terminate and Force Terminate sit directly under the header (name, PID, state) with a one-sentence explanation or reason beneath, not in a section at the foot of the inspector.

## Rationale

The inspector is long (usage, details, related). Putting the actions at the foot hides them below the fold in a small window and in the design's own renders. Under the header they are one step from the name of the program being ended, and the reason a button is disabled sits beside it.

## Related

- Story: [Ask a program to quit](../stories/007-ask-a-program-to-quit.md)
- Story: [Force a program to stop](../stories/008-force-a-program-to-stop.md)
- Story: [Understand why a program cannot be ended](../stories/010-understand-why-a-program-cannot-be-ended.md)
- Design: [Processes window](../designs/001-processes-window.md)
