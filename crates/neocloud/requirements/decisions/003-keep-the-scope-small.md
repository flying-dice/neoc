---
type: decision
decided_on: 2026-12-02
---

# Keep the scope small: KV instead of Durable Objects

No Durable Objects, WebSocket rooms or workflows. State lives in KV, SQL, queues and cache. The cheap extras are in: secrets, variables, cron and queues. Multi-node is required.

## Rationale

Do not inherit the complexity of the platforms NeoCloud sits between.

## Related

- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [Run work on a schedule](../stories/024-run-work-on-a-schedule.md)
- Story: [Set variables and secrets](../stories/025-set-variables-and-secrets.md)
