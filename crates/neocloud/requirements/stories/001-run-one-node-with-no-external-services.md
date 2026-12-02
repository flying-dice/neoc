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
- Every setting can be given as a flag or as an environment variable, and an empty value means unset.
- A node can be stopped with Ctrl-C or SIGTERM and stops its embedded database with it.

**Status today:** criteria 2, 3, 5 met; criterion 1 partly met (the README measures about 20 s and about 1 s, and the single-node compose file waits up to 120 s for health; no check asserts the 60 s and 5 s bounds); criterion 4 partly met (empty means unset for the text settings a compose file passes through (node, database, keys, token, Valkey, Kafka); numeric and path settings have no such rule).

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
