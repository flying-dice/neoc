---
type: decision
decided_on: 2026-11-30
---

# The canvas is always dark

The terminal canvas is black in both appearances. Only the bars around it follow light and dark.

## Rationale

Programs choose colours that assume a dark background. A light canvas would make many of them unreadable, and the sixteen colours are tuned to 4.5:1 against black. The bars follow the system so the window still belongs to the rest of VOS.

## Related

- Story: [Read the output](../stories/003-read-the-output.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
