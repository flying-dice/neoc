---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Deliver logs best-effort and keep them for a week

Log records are queued and written in batches, never on a request's path, and dropped if the writer falls far behind. They are kept for 7 days, a line is cut at 8,192 bytes, and every batch also goes to the telemetry adapters.

## Rationale

Logging must never slow or fail a request.

## Related

- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
- Story: [Install a telemetry adapter](../stories/036-install-a-telemetry-adapter.md)
