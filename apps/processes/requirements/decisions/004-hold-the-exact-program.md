---
type: decision
decided_on: 2026-11-30
---

# Hold the exact program, not its number

Choosing a program makes the backend hold a reference to that exact program. Ending can only reach that program, even if its PID has been reused. Each window has one choice; the backend keeps at most 64 and drops the oldest. Choices do not survive a restart.

## Rationale

A PID is only a number, and on a busy machine a number is reused. The person decides about the program they looked at, so only that program can be ended. The limit of 64 is a current limit, kept as a product rule so memory use is bounded; see the open question.

## Related

- Story: [End only the program I chose](../stories/009-end-only-the-program-you-chose.md)
- Story: [Understand why a program cannot be ended](../stories/010-understand-why-a-program-cannot-be-ended.md)
- Design: [Processes window](../designs/001-processes-window.md)
