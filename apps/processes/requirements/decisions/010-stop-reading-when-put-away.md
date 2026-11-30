---
type: decision
decided_on: 2026-11-30
---

# Stop reading when the window is put away

A window that is put away is not read, and is read again when it returns and when the host reconnects.

## Rationale

A monitor that reads a machine nobody is looking at makes the machine busier. Reading again on return means the person never sees old numbers as current.

## Related

- Story: [Choose how often to refresh](../stories/004-choose-how-often-to-refresh.md)
- Design: [Processes window](../designs/001-processes-window.md)
