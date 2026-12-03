---
type: decision
decided_on: 2026-12-02
---

# Pass payloads by reference

Requests, messages, KV values, SQL rows and cache maps reach scripts as `lib:json` handles onto one document held by the host. Scripts build replies with `json.object()` and `json.array()`, or let Postgres build the whole document. A Lua table exists only when the script asks for one. Handing a handle to the app needs no grant ([Hand platform values to apps without a grant](034-hand-platform-values-to-apps-without-a-grant.md)); a script may also return a plain table of plain values as a reply.

## Rationale

Large payloads are not copied into the VM, which keeps memory and time per request low.

## Related

- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Story: [Use my own SQL database](../stories/022-use-my-own-sql-database.md)
