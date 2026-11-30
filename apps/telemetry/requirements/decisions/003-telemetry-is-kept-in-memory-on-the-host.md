---
type: decision
decided_on: 2026-11-30
---

# Telemetry is kept in memory on the host

Telemetry shows what the host holds in memory. It is gone when the host restarts, and the window says so. The app stores nothing of its own.

## Rationale

The recording is for finding out why something just failed, not for an audit trail. Saying so in the list footer ("Kept on this host, in memory, until it restarts.") stops people expecting history that is not there. Whether to keep it longer is an open question on the index.

## Related

- Story: [Know how long data is kept](../stories/016-know-how-long-data-is-kept.md)
- Story: [Stay current while reading](../stories/014-stay-current-while-reading.md)
- Design: [Telemetry window](../designs/002-telemetry-window.md)
