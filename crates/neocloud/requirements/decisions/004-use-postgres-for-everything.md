---
type: decision
decided_on: 2026-12-02
---

# Use Postgres for everything in the default build

KV, cache (`UNLOGGED` tables), SQL (a schema and login per app), queues (`SKIP LOCKED`), secrets (ChaCha20-Poly1305 under the cluster key), logs and app bundles are all in Postgres. Nodes share nothing else. Only the cache, the queue and telemetry have other adapters; KV, SQL, secrets and bundles are Postgres only.

## Rationale

One dependency makes a cluster the same binary pointed at one database, and a single node needs nothing external ([embedded Postgres](019-embed-postgres-for-one-node.md)).

## Related

- Story: [Run a cluster of identical nodes](../stories/002-run-a-cluster-of-identical-nodes.md)
- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Story: [Use my own SQL database](../stories/022-use-my-own-sql-database.md)
- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [Set variables and secrets](../stories/025-set-variables-and-secrets.md)
