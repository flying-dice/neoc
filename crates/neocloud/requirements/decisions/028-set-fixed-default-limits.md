---
type: decision
decided_on: before 2026-12-02, inferred from the code
---

# Set fixed default limits for a call, memory and size

Defaults: 10 s per call (a handler, a message, a cron run, an app's load), a 64 MiB heap per VM, 2 VMs per app per node, 120 s idle before an app is unloaded, 8 MiB for an app's Luau and public files, 8 MiB for a request body and 10 s for an SQL statement. The first four are node settings; the sizes and the statement time are fixed.

## Rationale

One app cannot take a node down, and the limits fail with a clear message.

## Related

- Story: [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
