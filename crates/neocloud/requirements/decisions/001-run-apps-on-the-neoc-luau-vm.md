---
type: decision
decided_on: 2026-12-02
---

# Run apps on the neoc Luau VM

Apps are Luau programs on the neoc VM, not V8 isolates. Platform capabilities are reached with `require("neocloud:*")`, not through neoc's `lib:` and `vm` modules.

## Rationale

One runtime across neoc and NeoCloud; apps and their libraries run unchanged in both.

## Related

- Story: [Deploy an app from a folder](../stories/003-deploy-an-app-from-a-folder.md)
- Story: [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
