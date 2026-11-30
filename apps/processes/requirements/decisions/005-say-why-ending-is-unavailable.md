---
type: decision
decided_on: 2026-11-30
---

# Say why ending is unavailable instead of hiding it

When ending is unavailable the buttons stay, disabled, with the reason beside them, instead of disappearing. The program stays shown: a system process can be inspected, a program that quit is marked "Has quit".

## Rationale

A hidden control cannot be explained, and a person who sees no Terminate button will look for another way. A reason tells them whether to wait, choose again or ask an administrator.

## Related

- Story: [Understand why a program cannot be ended](../stories/010-understand-why-a-program-cannot-be-ended.md)
- Story: [Inspect a process](../stories/005-inspect-a-process.md)
- Design: [Processes window](../designs/001-processes-window.md)
