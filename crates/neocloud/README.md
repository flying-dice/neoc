# NeoCloud 1.0.0-rc.1

One binary that hot-deploys Luau apps onto the neoc VM, from a laptop to a multi-node cluster. It sits somewhere
between Lambda and Cloudflare Workers:

- **hot deploy:** a deploy is live on every node in milliseconds, with revisions, rollback and preview URLs;
- **lazy loading:** a node builds an app's VMs from storage on its first request and unloads them when idle;
- **platform APIs** behind `require("neocloud:*")`: HTTP, KV, a Valkey-shaped cache, SQL, queues, cron, env;
- **a sandbox, encrypted secrets and per-app logs;**
- **ports with swappable adapters** (Valkey, Kafka, Luau telemetry adapters);
- **a console and MCP tools**, served by every node.

The `neocloud` binary carries everything: the node, the console (Svelte, shadcn-svelte, Vite), the app templates,
and an embedded Postgres for a single node. Nodes are identical and share nothing but Postgres, so a cluster is
the same binary pointed at a shared database.

The design study it grew from is [`docs/spike.md`](docs/spike.md), written as "DarkSpark on neoc"; its status note
lists what changed since.

## Start

```sh
cargo install --path crates/neocloud      # or: bun run build (in crates/neocloud)
neocloud init my-app                      # from the hello template; `-t notes` for the Framework7 notes app
neocloud dev my-app
```

`neocloud dev` starts a local node with an embedded Postgres in `./.neocloud`, deploys each app directory, prints its
URLs, redeploys on every save and streams the apps' logs into the terminal:

```
NeoCloud  v1.0.0-rc.1 · dev
  console  http://127.0.0.1:8080/console/
  mcp      http://127.0.0.1:8080/mcp
  my-app   http://127.0.0.1:8080/apps/my-app/  af6e32848b218a57
  watching for changes · Ctrl-C to stop
04:24:04 my-app error message on jobs failed: …
```

The first run downloads the Postgres server into `~/.neocloud/postgres-server` (about 20 s, once); after that a node
starts in about a second.

| Command | What it does |
| --- | --- |
| `neocloud` / `neocloud serve` | run a node: console, control API, MCP and every app |
| `neocloud dev [dirs…]` | a local node that deploys app directories and redeploys them on save |
| `neocloud init <dir> [-t template]` | write a new app from a template bundled in the binary (`hello`, `notes`, `platform`, …) |
| `neocloud deploy [dir] [-l label]` | deploy an app directory; it is live on every node at once |
| `neocloud apps` | the apps and their live revisions |
| `neocloud logs <app> [-f]` | an app's logs |
| `neocloud secret set\|list\|delete` | write-only secrets (the value from the argument or stdin) |
| `neocloud rollback <app> <revision>` | make an earlier revision live again |

The client commands talk to `--url` / `NEOCLOUD_URL` (default `http://127.0.0.1:8080`) with `--token` /
`NEOCLOUD_TOKEN`. Every `serve` flag also reads its `NEOCLOUD_*` variable (`neocloud serve --help` lists them).

### An app

An app is a directory: its `.luau` modules, everything under `public/` (static files, `public/index.html` at `/`) and
an optional `neocloud.json`:

```json
{
  "app": "my-app",
  "entry": "main.luau",
  "vars": { "GREETING": "hello" },
  "crons": ["*/5 * * * *"],
  "queues": { "jobs": { "max_retries": 3 } }
}
```

### Examples

| Example | Shows |
| --- | --- |
| [`hello`](examples/hello) | HTTP, KV with TTL, a queue with retries and dead letters, cron, variables and secrets, a static page |
| [`notes`](examples/notes) | the Framework7 iPad Notes app from DarkSpark: the window from `public/`, a notes API on the app's own Postgres schema (Postgres builds every response document), grapheme-exact limits, an agent API of four operations |
| [`platform`](examples/platform) | the cache (Valkey API), SQL with an atomic batch, logs, and the sandbox's limits |
| [`collector`](examples/collector) | a target for a telemetry adapter |
| [`conformance`](examples/conformance) | the cache port's conformance suite |

## A cluster

```sh
cd crates/neocloud
bun run up                                # docker compose: Postgres, three nodes, nginx
neocloud deploy examples/notes --url http://127.0.0.1:3100 --token dev-token
open http://127.0.0.1:8788/apps/notes/
open http://127.0.0.1:3100/console/       # API token: dev-token
```

| Service | Role |
| --- | --- |
| `postgres` | the platform store and every default adapter |
| `node-a`, `node-b`, `node-c` | the `neocloud` image (`neocloud serve`) |
| `ingress` | nginx round-robin with no affinity. `:8788` apps; `:3100` API, MCP (`/mcp`) and console (`/console/`) |
| `valkey`, `kafka` | only with their override file |

Override files swap adapters: `-f compose.valkey.yaml` (cache on Valkey), `-f compose.kafka.yaml` (queue on Kafka).
`compose.single.yaml` runs one container with its embedded Postgres in a volume.

### Checks

```sh
bun run test         # against the cluster: poc.ts --failover --cron, mvp.ts, conformance.ts
bun run test:single  # mvp.ts against compose.single.yaml
bun run check        # console typecheck, clippy, unit tests
```

### Building

`cargo build -p neocloud` builds the console too when `bun` is on PATH (`build.rs` runs `bun run build` in
`console/` whenever its sources change) and embeds it; without bun it embeds an existing `console/dist`, or a page
saying how to build it. `bun run console` serves the console with hot reload against a node on `:8080`.
`--features embedded-postgres-bundled` also embeds the Postgres server, for machines without internet access.

## Writing an app: reference first

Payloads never become Lua tables. Each of these is a handle:

- the request (`req`);
- every JSON value: KV values, message bodies, SQL rows, cache maps and lists, which come back as `lib:json` handles onto one Rust-held document, with scalars as plain values;
- a queue message.

A table only exists when the script asks for one (`handle:to_table()`) or builds a small reply itself.

```lua
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local queue = require("neocloud:queue")
local json = require("lib:json")

http.on_request(function(req)                 -- req.method, req.path, req.query, req.node
  if req.method == "POST" then
    local order = req:json()                   -- one lib:json handle, not a table
    kv.put("order:" .. order:get("id"), order) -- stored straight from the handle
    queue.send("orders", order)
    return http.response(202, order)           -- sent straight from the handle
  end
  local out = json.object()                    -- compose handles into one document
  out:set("orders", kv.list({ prefix = "order:" }))
  return out
end)

queue.on_message("orders", function(message)   -- message.id, message.queue, message.attempts
  local order = message:body()                 -- a handle
  -- return to acknowledge; raise to retry (dead-lettered after max_retries)
end)
```

A handler returns:

- a string (text);
- a `lib:json` handle (JSON);
- `http.response(status, body?, headers?)`;
- a small table of plain values;
- `nil` (204).

## The platform modules

| Module | API |
| --- | --- |
| `neocloud:http` | `on_request(fn(req))`; `response(status, body, headers)`; `Request`: `method`, `path`, `query`, `node`, `header(name)`, `param(name)`, `text()`, `json()`, `length()` |
| `neocloud:kv` | `get(key)`, `put(key, value, { ttl })`, `delete(key)`, `list({ prefix, limit })` |
| `neocloud:cache` | Valkey-shaped:<br>• strings and counters: `get`, `set` (`ex`/`px`/`nx`/`xx`/`get`), `del`, `exists`, `incr`, `decr`<br>• expiry: `expire`, `ttl`<br>• hashes: `hset`, `hget`, `hdel`, `hgetall`, `hincrby`<br>• sorted sets: `zadd`, `zscore`, `zrem`, `zcard`, `zrange`, `zrangebyscore`<br>• helpers: `lock`, `unlock`, `rate_limit` |
| `neocloud:sql` | `query(sql, params)` (rows as one handle), `exec(sql, params)` (rows changed), `batch({ {sql, params, rows} })` (one transaction); the app's own schema and role |
| `neocloud:queue` | `send(name, body, { delay })`, `on_message(name, fn(message))` |
| `neocloud:cron` | `on_schedule(fn(cron, scheduled_time))` for the bundle's `crons` |
| `neocloud:env` | `get(name)`: variables, then secrets |
| `neocloud:node` | `name()`, `app()`, `revision()` |

Apps also get these neoc modules:

- `std:collections`, `std:io`, `std:path`, `std:task`, `std:time`;
- `lib:*`, except `test`, `compile`, `tempfile`, `vcr`, `archive` and `glob`;
- `vnd:jsonschema`, `vnd:quick_xml`, `vnd:serde_json`, `vnd:serde_yaml`, `vnd:toml`.

Apps don't get the filesystem, processes, raw sockets, the host environment, Docker, the keyring or raw database drivers.

## Sandbox and budgets

| Limit | Default | Setting |
| --- | --- | --- |
| Time per call: Luau's interrupt stops busy code, and a timeout abandons a call stuck waiting | 5 s (compose) | `NEOCLOUD_CALL_BUDGET_MS` |
| Heap per VM | 64 MiB | `NEOCLOUD_VM_MEMORY_MB` |
| VMs per app per node | 2 | `NEOCLOUD_POOL_SIZE` |
| Idle time before an app is unloaded | 120 s | `NEOCLOUD_IDLE_EVICT_SECS` |
| Bundle size | 8 MiB | |

## Ports and adapters

| Port | Default | Other adapters |
| --- | --- | --- |
| `kv`, `sql` | Postgres | — |
| `cache` | Postgres (`UNLOGGED` tables) | Valkey (`NEOCLOUD_VALKEY_URL`), checked by the conformance suite |
| `queue` | Postgres (`SKIP LOCKED`) | Kafka or Redpanda (`NEOCLOUD_KAFKA_BROKERS`). Delay tiers; partition leases and offsets kept in Postgres |
| `secrets` | Postgres, ChaCha20-Poly1305 under `NEOCLOUD_CLUSTER_KEY` | — |
| `telemetry` | Postgres (the `logs` table) | stdout (`NEOCLOUD_TELEMETRY_STDOUT=1`); **Luau adapters** |

`GET /api/platform` and the MCP tool `platform_info` report the active adapters.

## Luau adapters

An adapter is a Luau script on its own sandboxed neoc VM, installed through `POST /api/adapters`, MCP or the console. It is stored in Postgres and loaded by every node. Telemetry is the first adapter-capable port.

```lua
local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")      -- the config is a handle too

return {
  export_batch = function(batch)               -- one lib:json array handle
    local response = adapter.request("POST", url, batch)   -- sent from the handle; granted hosts only
    if response.status >= 300 then error("webhook answered " .. response.status) end
  end,
}
```

What an adapter can reach:

- **Network:** only through `adapter.request`, and only to the hosts in its `grants`; `lib:http` isn't offered.
- **Limits:** a 10 s budget and a 64 MiB heap.
- **Feedback loops:** `config.exclude_apps` keeps a sink's own destination app out of its batches, so a webhook back to the platform can't feed on itself.

See `adapters/webhook.luau`. Native modules for adapters come later.

## Control API, MCP and console

- **Control API:** `/api/*`, with `Authorization: Bearer $NEOCLOUD_API_TOKEN` (none needed when it isn't set).
  - apps, deployments, revision bundles, rollback;
  - secrets, KV inspection, an SQL runner, logs;
  - queues, test sends, dead letters and redrive;
  - invoke;
  - adapters, platform and cluster status;
  - project summaries (`/api/projects`) and templates (`/api/templates`, `POST /api/apps/{app}/init`).
- **MCP:** `/mcp`, Streamable HTTP with the same token. Tools: `platform_info`, `cluster_status`, `list_apps`, `list_revisions`, `deploy_app`, `rollback_app`, `invoke_app`, `read_logs`, `list_secrets`, `set_secret`, `delete_secret`, `kv_list`, `sql`, `send_queue_message`, `queue_status`, `redrive_dead_letters`, `list_adapters`.
- **Console:** `/console/` on every node (the root redirects there), embedded in the binary. Its look and flow come
  from DarkSpark's console:
  - projects: the cluster's nodes, a card per app with what it holds, new projects from a template;
  - per app: overview with a request runner, a code editor that deploys, deployments with previews and rollback,
    environment (variables and secrets), key-value, an SQL runner, queues with dead letters, live logs;
  - cluster (nodes, loaded apps, ports, limits) and adapters;
  - settings: theme, accent colour and corner radius.

## How the core works

| Concept | Mechanism | Where |
| --- | --- | --- |
| Hot deploy | bundle stored and active pointer flipped in one transaction, announced with `pg_notify`; loaded nodes swap pools, requests in flight finish on the old one | `store.rs`, `runtime.rs` `on_announce` |
| Lazy loading | first request: active revision, bundle from the local cache or Postgres, build the VM pool; concurrent first requests share one build | `runtime.rs` `get` |
| Previews | `/apps/<app>@<revision>/…` or `<revision>.<app>.<domain>` loads any stored revision on its own key | `runtime.rs` `preview` |
| Queues | `FOR UPDATE SKIP LOCKED` with a visibility timeout (Postgres), or partition leases (Kafka); at-least-once | `ports.rs`, `kafka.rs`, `workers.rs` |
| Cron | every node claims each occurrence with `INSERT … ON CONFLICT DO NOTHING` | `workers.rs` |
| Logs | batched writes to Postgres, fanned out to the telemetry sinks | `logs.rs`, `telemetry.rs` |

## Not yet

- native modules (`cpath`) for adapters;
- more adapter-capable ports;
- streaming responses and WebSockets;
- multi-tenant auth;
- an egress policy for apps' own `lib:http`.
