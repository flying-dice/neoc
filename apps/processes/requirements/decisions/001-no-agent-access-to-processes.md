---
type: decision
decided_on: 2026-11-30
---

# Give agents no access to processes

Agents get no operation that lists, inspects or ends processes. Processes is a person's tool: ending a program is the most consequential thing in the window and it is confirmed by a person each time.

## Rationale

Ending a program can lose work and cannot be undone. Nothing in the brief asks for agents to manage processes, and a read-only list alone would let an agent decide to end something it was never given. If agents are ever given a view, it should be proposed on its own, read-only first (as Skills does), with its own decision. No API proposal is written, because none is proposed.

## Related

- Story: [Agents do not see or end processes](../stories/015-agents-cannot-end-programs.md)
- Design: [Processes window](../designs/001-processes-window.md)
