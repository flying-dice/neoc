---
type: story
importance: "Must have"
---

# Run one node with no external services

As an operator or home-labber, I want to start NeoCloud with one command on a laptop or a small server, so that I can host apps without installing or running a database.

## Acceptance criteria

- `neocloud serve` with no database setting starts a node whose console, API, MCP and apps answer on the default address (`127.0.0.1:8080`) within 60 seconds of a first start and within 5 seconds of later starts.
- The first start downloads the database server once; the offline build (`--features embedded-postgres-bundled`) needs no network.
- State survives a restart: an app deployed before the node stopped serves again after it starts, with its KV, SQL data and secrets.
- Every setting can be given as a flag or as an environment variable, and an empty value means unset (text, numeric and path settings alike: an empty `NEOCLOUD_POOL_SIZE` is the default).
- A node can be stopped with Ctrl-C or SIGTERM and stops its embedded database with it.
- On a busy machine, a first initialization taking longer than five seconds can still complete within the first-start bound. A failed first setup identifies the stage and data directory, preserves saved credentials and permits another start after its cause is fixed.

**Status today:** the [one-node specifications](../../../../spec/neocloud/test_001_one_node.luau) cover criteria 1, 3, 4, 5 and 6. On Linux a six-second initdb delay passed the 60-second first-start bound, recovery from an incomplete initialization kept the same password, and the next start passed the five-second restart bound. Criterion 2 has separate executable checks for downloading once and for starting an empty bundled installation without a network interface beyond loopback. The bundled check also times a restart against the same data directory.

## Notes

Single node uses an embedded Postgres; see [Run single node on an embedded Postgres](../decisions/019-embed-postgres-for-one-node.md).

From the code:

- The default listen address is `127.0.0.1:8080`; the container image sets `0.0.0.0:8080`. The node is named after its host name unless `--node` is given.
- The node's own state (bundle cache, embedded database, the database's generated password) lives in `~/.neocloud`, or `./.neocloud` under `neocloud dev`. `--data-dir` moves it.
- The embedded database listens on the loopback address only, on a free port, so it serves one node. A cluster points every node at a shared Postgres with `--database-url`. A build without the embedded database refuses to start without one.
- Settings and defaults are listed in [Command line and node settings](../designs/009-command-line-and-node-settings.md).

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
