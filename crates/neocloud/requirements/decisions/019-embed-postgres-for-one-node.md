---
type: decision
decided_on: 2026-12-02
---

# Embed Postgres for a single node

A single node starts the real Postgres server as a child process. PGlite was rejected: it is WASM for JavaScript, single-connection, and has no usable Rust bindings.

## Rationale

The server listens on loopback only and stops with the node. One command to run, with the same database behaviour as a cluster.

## Related

- Story: [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- Story: [Develop with a local node that redeploys on save](../stories/008-develop-with-a-local-node-that-redeploys-on-save.md)
