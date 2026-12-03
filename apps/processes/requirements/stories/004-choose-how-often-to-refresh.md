---
type: story
importance: "Should have"
---

# Choose how often to refresh

As a person watching a misbehaving program, I want to choose how often the list updates, so that I can follow it closely or let the machine rest.

## Acceptance criteria

- The choices are 1 s, 2 s, 5 s and Never; the default is 2 s.
- The list says how often it updates, or that refreshing is off.
- With Never, nothing is read on a timer. The window is still read once when it returns, once when the host reconnects, and once after an ending.
- A window that is put away is not read, and is read again when it returns and when the host reconnects.
- A reading never starts before the previous one has finished, so slow readings do not pile up.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Start every window the same way](../decisions/008-start-every-window-the-same-way.md)
- Decision: [Stop reading when the window is put away](../decisions/010-stop-reading-when-put-away.md)
