---
type: decision
decided_on: 2026-11-30
---

# Environment values are hidden until shown

The inspector shows each environment variable’s name and hides its value as dots until the person chooses Show Values. The form shows what the person types.

## Rationale

Environment values are where passwords and tokens live, and a window is often shared on a screen. Names are enough to understand a container; values are one tap away.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Inspect a container](../stories/004-inspect-a-container.md)
