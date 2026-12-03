---
type: decision
decided_on: "before 2026-12-02 (inferred from the code)"
---

# A worker is never offered more than its parent

A worker a script starts with `std:thread` is built with the same module choices, the same permission policy and the same file and library sources as the script. An embedder that narrows what its scripts see must say how to build the narrowed worker; without that, workers are refused.

## Rationale

Threads are the obvious way round a per-script rule. Sharing one policy also keeps "asked once per run" true across workers.

## Related

- Story: [Workers never get more than the script that started them](../stories/025-workers-inherit-permissions.md)
- Story: [Embed the runtime with my own policy and source](../stories/019-embed-the-runtime.md)
