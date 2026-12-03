---
type: decision
decided_on: 2026-11-30
---

# Ask before the risky thing

Replacing a running shell and pasting several lines each ask first. Ending a shell that is already gone, and pasting one line, do not.

## Rationale

Both are one-tap actions with effects the person may not have meant: a lost long-running command, and commands run unread. A question that appears only when it matters is cheap. In the red alert Cancel is the default answer, so a stray Return keeps the shell.

## Related

- Story: [Confirm before replacing a running shell](../stories/016-confirm-before-replacing-a-running-shell.md)
- Story: [Confirm a multi-line paste](../stories/017-confirm-a-multi-line-paste.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
