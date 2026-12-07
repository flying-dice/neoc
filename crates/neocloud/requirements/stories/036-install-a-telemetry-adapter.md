---
type: story
importance: "Should have"
---

# Install a telemetry adapter

As a platform engineer, I want to upload a Luau script that receives every batch of app logs, so that I can forward them to my own system without changing the node.

## Acceptance criteria

- `POST /api/adapters`, MCP (`install_adapter`, `set_adapter_active`, `remove_adapter`) or the Adapters page installs a script with a name, the port `telemetry`, a JSON config and the hosts it may reach; installing a name again replaces it.
- A script that does not load, or does not return an `export_batch` function, is refused at install and nothing is stored.
- An installed adapter is active unless installed inactive; it can be deactivated, activated and removed, and every node reloads its adapters when that happens.
- An adapter reaches the network only through `adapter.request`, only to the hosts it was granted (`host` or `host:port`), follows no redirects, reads at most 8 MiB of an answer and waits 10 s by default (0.1 to 60 s).
- An adapter runs on its own sandboxed VM with a 10 s budget per batch and a 64 MiB heap, and can require only a short fixed list of modules (`@neoc/time`, `@neoc/json`, `@neoc/base64`, `@neoc/chrono`, `@neoc/compress`, `@neoc/crypto`, `@neoc/hash`, `@neoc/hex`, `@neoc/hmac`, `@neoc/random`, `@neoc/text`, `@neoc/url`, `neocloud:adapter`).
- A batch an adapter fails is logged on that node and dropped; other adapters and the app logs are not affected.
- `config.exclude_apps` keeps the listed apps out of the batches, so a sink's own destination cannot feed on itself.
- The Adapters page lists each adapter's name, port, granted hosts, size, install time and state.

**Status today:** criteria 1, 2, 3, 4, 5, 6, 7, 8 met.

Evidence from the code: (1) the script is at most 1 MiB; the port is the only one accepted in this version. (4) an adapter installed with no hosts installs and fails when it makes a request. (6) there is no retry.

## Notes

Every node loads every active adapter and exports the records it wrote itself. The adapter's own grants (hosts, and a fixed module list) are not the app grant model ([Open Questions](../index.md#contradictions-between-decisions-readme-and-code)). Native modules for adapters come later ([Telemetry takes Luau adapters only](../decisions/006-telemetry-takes-luau-adapters-only.md)).

## Related

- Design: [Console: Adapters](../designs/008-console-adapters.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Story: [See an app's logs and send them elsewhere](028-see-an-app-s-logs-and-send-them-elsewhere.md)
