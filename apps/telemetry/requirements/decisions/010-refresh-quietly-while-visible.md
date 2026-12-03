---
type: decision
decided_on: 2026-11-30
---

# Refresh quietly while the window is visible

While Telemetry is visible it re-reads what was recorded every few seconds. A refresh never moves the person’s place, closes what they opened, or overwrites a newer read with an older one. A failed refresh shows a banner and keeps what was on screen.

## Rationale

People read a trace while new calls arrive. A list that jumps or an open detail that closes defeats the purpose. The exact interval is a tuning choice, not a product requirement.

## Related

- Story: [Stay current while reading](../stories/014-stay-current-while-reading.md)
- Story: [Recover when telemetry cannot be read](../stories/015-recover-when-telemetry-cannot-be-read.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
