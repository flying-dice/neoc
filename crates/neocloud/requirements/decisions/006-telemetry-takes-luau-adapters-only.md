---
type: decision
decided_on: 2026-12-02
---

# Telemetry takes Luau adapters only

Telemetry adapters are Luau scripts on a sandboxed neoc VM. Native modules for adapters come later; WASM adapters were dropped.

## Rationale

One adapter language and one sandbox, the same as apps.

## Related

- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
