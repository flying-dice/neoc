# Spike: DarkSpark on the neoc Rust host

Status: spike, 2026-12-02. Source: a read of `~/Projects/neoc` at `c8a7bd79` against what DarkSpark does on celld today.

> **Superseded in part: built as NeoCloud.** This spike was carried through to an rc1 candidate in the neoc repo, as
> the `neocloud` crate (branch `feat/darkspark-poc`; handover in that worktree's `CLAUDE.md`, manual in
> `crates/neocloud/README.md`). Decisions made after this document, which take precedence over it:
>
> - The product is **NeoCloud**, a single `neocloud` binary. Apps require `neocloud:*`, not `darkspark:*`.
> - **Adapters are Luau scripts** on a sandboxed neoc VM (native/cpath modules later). The WASM adapter design below
>   was dropped.
> - **Reference first:** payloads reach scripts as `lib:json` handles, never tables.
> - **Postgres for everything** in the vanilla build, the bucket included for now. Valkey and Kafka are opt-in
>   adapters chosen by config.
> - **A single node needs no external Postgres** (embedded `postgresql_embedded`).
> - **The console** is Svelte + shadcn-svelte + Vite, styled after DarkSpark's.
> - **Zero trust:** an app VM gets no modules; it declares `apis` in `neocloud.json` and a person grants them, so the
>   module allowlist below is per app, not global.

## The target

A small platform between Lambda and Cloudflare Workers, without inheriting either one's complexity:

- **Apps are Luau handlers** on the neoc Lua VM, hot-deployed over an API or MCP, with revisions and rollback.
- **Triggers:** HTTP requests, cron and queue messages.
- **State lives outside the handler** in plain shared stores: **KV**, **SQL**, a **bucket** and **queues**.
- **Configuration:** variables and secrets.
- **Multi-node from day one.** Any node serves any app, nodes can be added or lost at any time, and no node owns anything.

**Deliberately out:** Durable Objects, WebSocket rooms, workflows, Dynamic Workers, and KV coordination primitives (versions, atomic multi-key writes, leases).

- When an app needs transactions, it uses SQL.
- When it needs background or delayed work, it uses a queue or cron.

These can be added later if real apps need them. None is designed in.

## Short answer

Stateless handlers over shared storage is what makes multi-node simple. Nodes are identical `darkspark-host` processes behind a load balancer. All durable state lives in **Postgres**, plus an **S3-compatible bucket** and **Valkey** when the deployment configures them (section 6). Nodes hold only caches: compiled bundles and warm VMs. There's no ownership, no leader and no consensus.

- **Reuse from neoc and vOS:**
  - the Luau VM and the safe `lib:` toolkit (fetch, crypto, hash, json, tracing);
  - vOS's per-app VM with atomic hot swap and full teardown (`take_over`, `Life::shutdown`);
  - the contract-checked RPC bus and MCP tool derivation.
- **Replace:** vOS's local SQLite and files with Postgres and S3, and its URL-based installs with a revision store.
- **Build:**
  1. the cluster plumbing: shared state, deploy propagation, node heartbeat;
  2. upload and revisions;
  3. HTTP ingress;
  4. a sandbox with a module allowlist and budgets;
  5. the `darkspark:*` modules plus the cheap extras;
  6. the REST/MCP control plane and console.

## Topology

```
                 load balancer (any; no session affinity)
                ┌──────────────┼──────────────┐
          ┌───────────┐  ┌───────────┐  ┌───────────┐
          │  node A   │  │  node B   │  │  node C   │   identical darkspark-host processes
          │ ingress   │  │ ingress   │  │ ingress   │   - serve any app's HTTP
          │ VM pools  │  │ VM pools  │  │ VM pools  │   - load an app's revision lazily, evict when idle
          │ dispatcher│  │ dispatcher│  │ dispatcher│   - consume queues, tick cron
          │ control   │  │ control   │  │ control   │   - REST + MCP on every node
          └─────┬─────┘  └─────┬─────┘  └─────┬─────┘
                └──────────────┼──────────────┘
          ┌────────────────────┴───────────────────┐
          │ Postgres                                │  S3-compatible bucket (MinIO locally)
          │  apps, revisions, drafts, secrets       │   revisions/<sha256>   (bundles)
          │  kv, queues, cron_runs, nodes, logs     │   apps/<app>/…         (app buckets)
          │  one schema per app for app SQL         │
          └─────────────────────────────────────────┘
```

- **Platform APIs** live behind `require("darkspark:<m>")` in DarkSpark crates, registered by the host as vOS registers `vos:app`. neoc stays a general-purpose runtime.
- **Shared core:** extract the app-host core (VM per app, hot swap, teardown, RPC bus, MCP tools) from `vos-application` and `vos-lua`. Both hosts use it, and vOS apps can move across later.

## How multi-node works

| Concern | Mechanism | Why it stays simple |
| --- | --- | --- |
| **Routing** | any node accepts any request; the load balancer needs no affinity | handlers keep no state between requests |
| **App loading** | a node loads an app's active revision on its first request (bundle from S3, cached on local disk by sha256), keeps a small VM pool, and evicts idle apps under a per-node memory budget | nodes run only what they receive traffic for, so app count scales with nodes |
| **Hot deploy** | the bundle is written to S3 and the active pointer flipped in Postgres in one transaction, then `NOTIFY darkspark_deploy`. Nodes holding that app swap with `take_over`; others load it on demand. A few-second poll covers missed notifications | the deploy call returns when the pointer flips. `?wait=all` waits until every live node reports the new revision. Old and new run side by side for about a second |
| **Migrations** | run once, by the node handling the deploy, under a Postgres advisory lock per app, before the pointer flips | other nodes still run the old code during the migration, so migrations must be additive (expand-only). Rollback never touches data |
| **Queues** | rows in Postgres; every node's dispatcher claims due messages with `SELECT … FOR UPDATE SKIP LOCKED` and sets a visibility timeout | at-least-once. If a node dies mid-batch, its messages reappear after the timeout |
| **Cron** | every node ticks each minute and claims each occurrence with `INSERT INTO cron_runs (app, cron, scheduled_at) … ON CONFLICT DO NOTHING`; the winner runs it | exactly one run per occurrence, with no leader to elect or fail over |
| **KV expiry, log retention** | any node sweeps in batches, using `SKIP LOCKED` | no singleton job |
| **Secrets** | the secrets port: Postgres by default, encrypted with a cluster key, or an external manager such as Vault through an adapter (section 6) | a change is a new revision, so it propagates like a deploy |
| **Membership and health** | each node heartbeats a row in `nodes` (version, apps loaded, memory); stale rows mean dead nodes | used for status and `wait=all` only. Correctness never depends on it |
| **Node loss** | the load balancer drops it, queue claims time out, cron is already claim-based | nothing to recover or hand over |

The scaling limit is Postgres. Connection pooling (PgBouncer) and read replicas take it a long way. Partitioning the KV and queue tables is the next step, and far off.

This avoids celld's two costs: no bucket round trip on every write, and no per-object ownership.

## What to build

### 1. Deploy: upload, revisions, rollback

vOS installs by URL only, keeps no code, re-fetches `source_url` on every restart, and refuses older versions.

- **Upload:** `POST /api/apps/{app}/deployments` with the bundle: manifest, `app.luau`, migrations and `public/`. The same goes through MCP `deploy_app`. `bun run deploy` builds with the existing Vite plugin (TypeScript to Luau works today, as in `apps/todos`) and uploads.
- **Revision store:** content-addressed bundles in S3, and `revisions` plus an active pointer in Postgres.
- **Rollback:** flip the pointer to an earlier revision, propagated like any deploy. Data is untouched.
- **Swap fix:** start the new VM's background work only after it has replaced the old one. Today a failed reload leaves the old VM with its background tasks already stopped (`runtime.rs:348-350`).

### 2. HTTP ingress and `darkspark:http`

- **Ingress:** axum on every node routes `/{app}/…` and `{app}.{domain}`. `public/` files are served from the cached revision.
- **Handler:** `http.on_request(function(req, ctx) ... return { status, headers, body } end)`. Requests and responses are buffered, Lambda style, with size caps. Streaming and WebSockets are left out.
- **VM pool:** a VM runs one call at a time, interleaving only on waits, so each node keeps up to N VMs per app and grows the pool with load.

### 3. Sandbox and budgets

vOS apps get `std:fs`, `std:process` and Docker with no limits, by design (`app.rs:104`, `vm.rs:6-7`). That's fine for a homelab, but not for code agents deploy.

- **Allowlist:** the safe `lib:` modules plus `darkspark:*` and nothing else. No `std:fs`, `std:process`, `std:net`, `std:env`, Docker, keyring or raw SQLite drivers. Built on `modules::install_allowed`.
- **Budgets:** a per-invocation time and instruction limit through Luau's interrupt callback, a per-VM memory limit, and size caps on requests, responses, KV values, queue messages and objects.
- **Egress:** outbound fetch blocks private address ranges by default, reusing `vos-fetch`'s rules.
- **Isolation of state:** every row and key carries the app id. Each app's SQL runs as its own Postgres role, confined to its own schema.
- **Control plane auth:** API tokens. One operator for now, and tenants are additive later.

### 4. The modules

Each module below is a port (section 6). The backing column describes its default Postgres or S3 adapter. Deployments can override any of them.

| Module | API | Backing | Size |
| --- | --- | --- | --- |
| `darkspark:http` | `on_request(fn)`; outbound uses `lib:http.fetch` | ingress | M |
| `darkspark:kv` | `get`, `get_many`, `put(key, value, { ttl?, metadata? })`, `delete`, `list({ prefix?, cursor?, limit? })` | a Postgres table keyed by (app, key), with `expires_at` and `metadata` columns | S |
| `darkspark:sql` | `query(sql, params)`, `exec`, `batch(statements)` in one transaction, `migrate` | a Postgres schema and role per app; named extra databases are extra schemas | M |
| `darkspark:bucket` | `put(key, body, { content_type?, metadata? })`, `get`, `head`, `delete`, `delete_many`, `list({ prefix?, delimiter?, cursor? })` | S3 under `apps/<app>/`; metadata as S3 object metadata, listing with S3's own prefix and delimiter, so there's no index to keep | S |
| `darkspark:queue` | `send(name, body, { delay? })`, `send_batch`; `on_message(name, fn(batch))` with `message:ack()` / `message:retry({ delay? })`; per-queue `max_retries` and an optional dead-letter queue in the manifest; dead-letter list with redrive and discard | Postgres tables (`visible_at`, `attempts`), dispatchers on every node. Semantics ported from DarkSpark's tested implementation: ack wins, a throw retries the unsettled, exhausted messages are dead-lettered | M |
| `darkspark:cache` | a **Valkey-shaped** API (see 4a), so apps written against it run unchanged when the backend becomes real Valkey | POC: `UNLOGGED` Postgres tables. Later: Valkey, by config | M |
| `darkspark:env` | `env.NAME` for variables and secrets | variables in the manifest; secrets as below | S |
| cron | `crons` in the manifest call `on_schedule(fn(event))` | claim-per-occurrence, above | S |

App-to-app calls keep vOS's `RPC.send_request`. Any node can run any app, so the call loads the callee locally if needed; no cross-node RPC is involved.

### 4a. `darkspark:cache`: the Valkey API, backend-swappable

Most apps end up needing Valkey (caching, counters, rate limits, locks, leaderboards, pub/sub), so the API is covered from day one. It runs on Postgres in the POC and on Valkey when a deployment wants the throughput, behind a `CacheBackend` trait. A deployment uses Valkey simply by configuring a Valkey host (section 6).

**Rule:** a command is in the API only if both backends give it the same semantics, so switching backend never changes app behaviour. Command names and arguments follow Valkey, in lowercase Luau methods, so the Valkey docs apply.

| Group | Commands | On Postgres (`UNLOGGED` tables, one statement each) |
| --- | --- | --- |
| Strings | `get`, `set(key, value, { ex?, px?, nx?, xx?, get? })`, `mget`, `mset`, `del`, `exists`, `getdel`, `append`, `strlen` | a `(app, key)` table with `value` and `expires_at`; `nx`/`xx` via `INSERT … ON CONFLICT` and conditional `UPDATE` |
| Counters | `incr`, `incrby`, `decr`, `decrby`, `incrbyfloat` | `INSERT … ON CONFLICT DO UPDATE SET value = value + n RETURNING value` |
| Expiry | `expire`, `pexpire`, `expireat`, `ttl`, `pttl`, `persist` | the `expires_at` column, filtered on every read, swept in batches |
| Hashes | `hget`, `hset`, `hmget`, `hgetall`, `hdel`, `hincrby`, `hexists`, `hlen`, `hkeys` | a `(app, key, field)` table; the TTL lives on the key's row |
| Lists | `lpush`, `rpush`, `lpop`, `rpop`, `lrange`, `llen`, `ltrim` | a `(app, key, position)` table with head and tail counters |
| Sets | `sadd`, `srem`, `smembers`, `sismember`, `scard` | a `(app, key, member)` table |
| Sorted sets | `zadd`, `zrem`, `zscore`, `zincrby`, `zrange` (by rank, by score, `rev`, `limit`), `zrank`, `zcard`, `zcount`, `zremrangebyscore` | a `(app, key, member, score)` table, indexed on score |
| Keys | `scan(cursor, { match?, count? })`, `type`, `rename` | keyset pagination over the key table, `LIKE` for `match` |
| Pub/sub | `publish(channel, message)`, `subscribe(channel, fn)` within a running invocation or `wait_until` task | `LISTEN/NOTIFY` (8 KB payload cap, enforced on both backends) |

**Deliberately left out:** these don't map cleanly onto Postgres, or would tempt apps into Valkey-only behaviour.

- `MULTI`/`EXEC` and `WATCH`;
- `EVAL` (Lua scripts);
- blocking pops (`BLPOP`, …);
- streams (use `darkspark:queue`);
- cluster and admin commands.

**Notes:**

- **Namespacing:** keys are per app. On Valkey the host prefixes every key with `app:<id>:`, and apps never see the prefix.
- **Common patterns come as small Luau helpers** on top of these commands:
  - `cache.lock(key, ttl)` is `set` with `nx` and `px`;
  - `cache.rate_limit(key, limit, window)` is `incr` plus `expire`;
  - `cache.remember(key, ttl, fn)` is get-or-compute.
- **Durability is the same contract on both backends:** a cache can lose data. That's what `UNLOGGED` gives on Postgres, and it matches Valkey without AOF.
- **Conformance:** one test suite runs against both backends in CI, so the "same semantics" rule is checked rather than hoped for.

### 4b. The cheap extras: all included

Each is small, adds no subsystem, and is already in vOS or neoc, or designed and tested in DarkSpark on celld.

| Feature | What the app or operator gets | How |
| --- | --- | --- |
| **Secrets** | `env.API_KEY`; set, list (names only) and delete through the API, MCP and console; values never returned or logged | the secrets port (section 6): Postgres by default, encrypted with the cluster key (`lib:crypto` AEAD), or Vault and other managers by reference; a change rolls the active revision; dropped from logs by name, as vOS telemetry already does |
| **Variables** | `env.NAME` plain strings, visible in the console | `vars` in the manifest, versioned with the revision |
| **Static assets** | `public/` files with correct content types; `index.html` for directories | ingress, from the cached revision |
| **Custom hostnames** | `{app}.{domain}` as well as `/{app}/…` | host-header routing; TLS stays at the load balancer |
| **SQL batch and named databases** | atomic `batch`; `sql.open("analytics")` | one transaction; extra schemas |
| **Outbound fetch** | `lib:http.fetch` with an egress policy | exists; add the private-range block |
| **Crypto and encoding** | hashing, HMAC, signing, AEAD, random, UUID, base64, hex, JSON, URL, regex, dates, templates | existing `lib:` modules |
| **`ctx.wait_until(fn)`** | work that finishes after the response | a task registered in the VM's `Life`, under the invocation budget |
| **Per-app logs and traces** | logs, traces and handler errors, searchable per app, kept across restarts and nodes, tagged with the node | the `telemetry` port's `postgres` sink (section 6); other sinks such as OTLP or vendors are added by config |
| **Invoke** | test requests from the console or MCP (`invoke_app`), showing status, headers, body and the node that served them | the ingress, called internally |
| **Rollback** | one click, API call or MCP tool | the active pointer |
| **Drafts** | edit in the console or with MCP `write_file`, deploy when ready | a drafts table, as DarkSpark has today |
| **API docs per app** | an attached OpenAPI document shown in the console | DarkSpark's spec storage, ported |
| **Cluster status** | `/healthz`; nodes with version and memory; per-app status, last error, and which nodes have it loaded | the `nodes` heartbeat plus `used_memory()` per VM (`vm.rs:853`) |
| **Preview deployments** | every revision reachable at `{revision}.{app}.{domain}` before (or without) going live | the ingress resolves the revision from the hostname instead of the active pointer; lazy loading does the rest |
| **Gradual rollouts** | send a percentage of traffic to a new revision, then promote it or roll back | a `split` on the active pointer (revision, weight); the ingress picks per request |
| **Live log tail** | stream an app's logs in the console and over MCP | `LISTEN/NOTIFY` on the log insert path |
| **Full-text search** | `darkspark:search`: `index(doc_id, fields)`, `query(text, { limit, filter })`, `remove(doc_id)` | Postgres full-text search (`tsvector` + GIN) in the app's schema; no extra service |
| **Ingress rate limits** | per-app limits by client IP, path or header, declared in the manifest | `cache.rate_limit` at the ingress |
| **Auth gate** | an optional bearer-token or SSO (OIDC) check in front of an app or some of its paths, like Cloudflare Access; the verified identity reaches the handler as `ctx.identity` | ingress middleware; OIDC settings per app |

### 5. Control plane

REST + OpenAPI and MCP tools on every node, covering apps, deployments, rollback, variables, secrets, queues (test send, stats, dead letters, redrive), logs, invoke and cluster status.

Port DarkSpark's React console. Its Source, Deployments, Environment, Storage, Objects and Queues pages map across, and a Cluster page shows nodes.

### 6. Ports and adapters: features follow the platform's config

The platform defines **ports**: the interfaces behind each optional capability. **Adapters** implement them, chosen by config, the way Spring Boot auto-configures a bean when its properties are present. First-party adapters ship in the host. Vendors can add their own without rebuilding or forking the host.

Postgres is the only required backing service. Every other port is optional, and configuring an adapter for it adds or upgrades a feature. One binary serves every shape of deployment, from a Postgres-only homelab to a full cluster.

#### Ports

A port is a versioned interface written in WIT, the WebAssembly interface language, e.g. `darkspark:cache@1.0.0`. WIT is the single source of truth: the built-in Rust traits, the WASM adapter bindings, the sidecar protocol and the docs are all generated from it.

Apps never see a port directly. They see the Luau module (`darkspark:cache`), and the host translates calls into port calls.

Before an adapter sees a call, the host has already handled:

- **per-app scoping:** adapters receive a namespace and never an app's raw keys;
- budgets and timeouts;
- a tracing span per call;
- metrics;
- a circuit breaker per adapter.

So an adapter is only a backend. It can't see or affect another app's data.

**Every app-facing API is a port.** Each has a default adapter on Postgres (or none, for additions), so a Postgres-only deployment works out of the box, and any of them can be swapped by config.

**Ports, not fixed, unless it's the platform itself.** The only parts that aren't overridable are the platform's own machinery:

- the **platform store**: apps, revisions and the active pointer, drafts, secret references, cron claims, node heartbeats. It's always Postgres, the one required dependency;
- the VM runtime, ingress routing, the deploy flow, budgets and the sandbox;
- variables, which are part of the revision, and the cron scheduler.

| Port | Kind | Luau module | Default | Other adapters |
| --- | --- | --- | --- | --- |
| `kv` | Upgrade | `darkspark:kv` | `postgres` | `valkey` (with AOF persistence), `foundationdb`, `tikv` (built-in); DynamoDB, Cosmos DB, Firestore (WASM, all HTTP APIs) |
| `sql` | Upgrade | `darkspark:sql` | `postgres` (schema per app) | any Postgres-wire-compatible database: CockroachDB, YugabyteDB, Neon, Aurora, AlloyDB (built-in, same driver). The dialect is part of the port's contract, so the adapter changes where the data lives, never the SQL apps write |
| `sqlite` | Addition | `darkspark:sqlite` | none | `libsql`; Cloudflare D1 or Turso through their HTTP APIs (WASM) |
| `cache` | Upgrade | `darkspark:cache` | `postgres` (`UNLOGGED`) | `valkey`, Redis-compatible services such as ElastiCache or Upstash (built-in, same protocol) |
| `queue` | Upgrade | `darkspark:queue` | `postgres` | `kafka` (and Redpanda), `nats` (JetStream), `rabbitmq` (built-in); SQS, Google Pub/Sub, Azure Service Bus (WASM) |
| `blob` | Addition | `darkspark:bucket` | none | `s3` (any S3-compatible store), `gcs`, `azure-blob`, `filesystem` (a shared volume, for small installs) |
| `search` | Upgrade | `darkspark:search` | `postgres` (full-text search) | Meilisearch, Typesense, OpenSearch, Elasticsearch (WASM, HTTP APIs) |
| `vector` | Addition | `darkspark:vector` | `pgvector`, when the extension is installed | Qdrant, Weaviate, Pinecone (WASM) |
| `secrets` | Upgrade | `env.NAME` | `postgres` (encrypted with the cluster key) | `vault` (and OpenBao, built-in); AWS Secrets Manager, GCP Secret Manager, Azure Key Vault, 1Password, Infisical, Doppler (WASM) |
| `ai` | Addition | `darkspark:ai` | none | `anthropic`, `openai-compatible` (built-in); Bedrock, Vertex, local Ollama (WASM) |
| `email` | Addition | `darkspark:email` | none | `smtp` (built-in); SES, SendGrid, Postmark, Resend (WASM) |
| `database` | Addition | `darkspark:pg`, `darkspark:mysql` | none | `postgres-pool`, `mysql-pool` (built-in, pooled outbound, like Hyperdrive); others as sidecars |
| `egress` | Upgrade | `lib:http.fetch` (unchanged) | `direct` (private ranges blocked) | `proxy` (send outbound traffic through a corporate HTTP proxy, with allowlists) |
| `telemetry` | Sink (several at once) | `lib:tracing`, `lib:log` | `postgres` (feeds the console) | `otlp`, `stdout` (built-in); Datadog, Axiom, Sentry, Better Stack (WASM) |
| `bundles` (internal) | Upgrade | none | `postgres` | `blob` (whenever a blob adapter is set) |

What a port must define, so overriding stays safe:

- **The contract:** a WIT interface plus written semantics. That covers consistency (read-your-writes on KV and SQL), ordering (none promised on queues), delays ("not before"), TTL precision, list order (lexicographic for KV and blob) and size limits.
- **A conformance suite.** The default Postgres adapter is its first passing implementation, and every other adapter, built-in or vendor, must pass the same suite.
- **Declared capabilities** where adapters genuinely differ, e.g. a KV adapter that can't list by prefix. The host checks an app's manifest against the active adapter's capabilities at deploy, rather than failing at run time.
- **A migration path.** The host can copy data between adapters during a rolling switch: KV, blob and search copy their data, queues drain and copy their dead letters, cache starts empty. Switching an adapter is therefore a managed operation, not an edit to a config line.

#### The telemetry port

Every node already produces OpenTelemetry-shaped data: vOS records spans and logs this way, and every waiting `lib:`/`vnd:` call is automatically a span. The port carries three signals:

| Signal | Sources |
| --- | --- |
| **traces** | ingress, handler, port calls and outbound fetch, plus app spans from `lib:tracing` |
| **logs** | app logs and handler errors, platform events (deploys, swaps, evictions, dead letters) |
| **metrics** | per app: requests, latency, errors, VM count and memory, queue depth, cache hit rate; per node: memory, loaded apps |

Every record carries `app`, `revision`, `node` and trace ids.

How it works:

- **The adapter interface** is `export(batch)`, plus an optional `query(filter)`. The host batches records and calls every configured sink asynchronously. The console's log, trace and live-tail views use whichever sink supports `query`. That's the `postgres` sink by default, but a Loki or Tempo adapter could serve them instead.
- **Never in the request path:**
  - bounded buffers per sink;
  - when a sink falls behind, the host samples traces first, then drops debug logs, then drops with a counter, and never blocks;
  - a failing sink trips its circuit breaker, raises a health warning, and leaves the other sinks unaffected.
- **Redaction happens in the host before export:** secret-named fields, secret values and authorization headers are removed. A third-party sink never sees what the app's own logs must not contain.
- **Per-app routing (later):** an app can add its own OTLP endpoint in its manifest, so a team's app reports to its own backend as well as the platform's.

```toml
[telemetry.postgres]             # default sink; powers the console
retention = "7d"

[telemetry.otlp]                 # standard OpenTelemetry export
endpoint = "https://otel-collector.internal:4318"
headers_secret = "OTEL_HEADERS"
signals = ["traces", "metrics", "logs"]

[telemetry.datadog]              # a vendor WASM adapter, alongside the others
adapter = "datadog-telemetry@1"
config = { api_key_secret = "DD_API_KEY", site = "datadoghq.eu" }
grants = { outbound = ["*.datadoghq.eu:443"] }
```

Vendor adapters are the easiest case for the WASM form: an exporter only needs outbound HTTPS (`wasi:http`), so there's no driver or socket issue, and batching keeps the host↔component overhead negligible. Datadog, Axiom, Sentry (errors) and Better Stack are all plain HTTP APIs.

A Prometheus `/metrics` endpoint on every node is a cheap built-in addition for scrape-based setups.

#### The secrets port

Most organisations already keep secrets in a manager, and policy says they stay there. The port leaves the app side unchanged (`env.API_KEY`) and lets the backend vary.

- **References, not values.** With an external adapter, the platform stores only a reference, such as `API_KEY = "vault://kv/payments#stripe_key"`. The value never touches Postgres. The default `postgres` adapter keeps today's design: a write-only value, encrypted with the cluster key.
- **Resolved at activation.** Values are fetched when a revision is loaded on a node, not per request, and cached in that node's memory only. They're never logged or exported; the telemetry redaction covers them.
- **Rotation without a redeploy.** An adapter can report that a secret changed, by polling or through Vault's lease renewals. The host then rolls the active revision, exactly as setting a secret does today.
- **Least privilege.** A secrets adapter is the most sensitive kind there is, which is where the WASM form's grants matter most. The Vault adapter can reach `vault.internal:8200` and nothing else. It authenticates with a node identity (Vault AppRole or Kubernetes auth, a cloud IAM role), never with a long-lived token in config.
- **The cluster key itself** can come through this port, from KMS or Vault Transit, so no node holds key material in its environment.

```toml
[ports.secrets]
adapter = "vault"
config = { address = "https://vault.internal:8200", auth = "approle", role_id_env = "VAULT_ROLE_ID", secret_id_env = "VAULT_SECRET_ID", mount = "kv" }
```

#### The queue port: Kafka instead of Postgres

`darkspark:queue` keeps its API: `send` with an optional delay, `on_message` batches, per-message `ack` and `retry`, `max_retries`, a dead-letter queue, and redrive. A deployment can move that whole port onto Kafka, or any Kafka-compatible broker such as Redpanda, for throughput, retention, or an organisation's existing streaming platform.

The `kafka` adapter maps the contract onto Kafka like this:

| `darkspark:queue` | On Kafka |
| --- | --- |
| a queue | a topic `ds.<app>.<queue>`, created by the adapter with a configured partition count |
| consumers on three nodes | one consumer group per queue. Kafka's group rebalancing spreads partitions across the nodes, so DarkSpark needs no coordination of its own |
| `ack` | the offset is committed after the batch is settled: at-least-once, as on Postgres |
| `retry({ delay })` and `send(…, { delay })` | **retry topics** (`ds.<app>.<queue>.retry.<tier>`, e.g. 10 s, 1 min, 10 min, 1 h): the message is republished to the right tier with its attempt count in a header, and a tier consumer holds it until it's due. This is Spring Kafka's non-blocking retry pattern |
| `max_retries` and the dead-letter queue | after the last attempt, the message goes to `ds.<app>.<queue>.dlq`, or to the configured dead-letter queue's topic |
| the dead-letter list, redrive and discard | the adapter's optional `dead_letters`, `redrive` and `discard` operations read and republish the DLQ topic, so the console and MCP work unchanged |

Contract notes, kept honest by the queue port's conformance suite:

- **Delays are a minimum, not an exact time.** The port promises "not before"; Kafka rounds up to the next tier, and Postgres is exact.
- **No ordering promise.** The port gives none, and a retried message leaves its partition's order on both backends. Apps that need ordering use SQL.
- **Batch sizes may differ.** The contract only promises "up to N".

Kafka's protocol is a binary TCP protocol, so `kafka` is a **built-in** adapter (a Rust client such as `rskafka`, or `rdkafka`), not a WASM one; see the note on drivers below. Other brokers follow the same pattern:

- NATS JetStream has native ack, redelivery and delay, so it maps even more directly;
- Amazon SQS is an HTTP API and suits a WASM adapter;
- RabbitMQ would be built-in.

```toml
[ports.queue]
adapter = "kafka"
config = { brokers = ["kafka-1:9092", "kafka-2:9092", "kafka-3:9092"], partitions = 6, retry_tiers = ["10s", "1m", "10m", "1h"], sasl_secret = "KAFKA_SASL" }
```

Switching a running deployment's queue adapter is a migration, not a flip:

1. New sends go to the new adapter.
2. The old adapter drains its backlog.
3. The dead-letter list is copied across.

The host runs these steps during the rolling switch.

**Later, not now:** consuming an *existing* topic the organisation already has, like Lambda's event source mappings, is a natural extension of the same adapter. It needs schema and offset policy decisions, so it's left out of this design.

#### Three forms of adapter

| Form | What it is | When to use it | Isolation |
| --- | --- | --- | --- |
| **Built-in** | a Rust crate compiled into the host, behind a Cargo feature | first-party adapters; the fastest path | none needed: it's our code |
| **WASM component** | a single `.wasm` file implementing the port's WIT world, run by `wasmtime` inside the host | **the standard vendor format**: drop in `memcached-cache.wasm`, `sendgrid-email.wasm`, `bedrock-ai.wasm` | sandboxed; only the capabilities the operator grants (outbound hosts and ports, named secrets); memory and fuel limits; a trap fails the call, not the node |
| **Sidecar** | a separate process speaking the port over gRPC on a Unix socket, like Terraform providers | vendors that need native libraries or their own runtime (a proprietary client SDK, a JVM driver) | process boundary; a crash restarts the sidecar, not the node |

**Why not native `.so`/`.dll`:**

- Rust has no stable ABI, so a native adapter would have to match the host's exact compiler and dependency versions, or cross an unsafe C boundary.
- It would run unsandboxed in the node's process, so one bad vendor library takes down every app on the node.
- It would need a separate build per OS and architecture.

A WASM component gives the same drop-in experience with none of those problems: one file runs on every platform. A vendor that truly needs native code ships it as a sidecar.

Performance: ports are I/O-bound (a network call to Valkey, SMTP or a model API), so a WASM component's call overhead, in microseconds, disappears behind the network round trip. Pure computation inside a component runs at roughly 1.1–1.5× native.

**Drivers:**

- WASI 0.2 gives components TCP through `wasi:sockets`, scoped by grant, so a component can reach a database or broker.
- The limit is the driver ecosystem. Native C client libraries can't be linked in, and async socket drivers are immature until WASI 0.3 lands.
- The rule of thumb:
  - HTTP APIs (secrets managers, telemetry vendors, email, SQS) → WASM;
  - binary TCP protocols with mature Rust clients (MySQL, Postgres, Kafka, RabbitMQ) → built-in;
  - anything needing a vendor's native library (Oracle, DB2, ODBC) → sidecar.
- A one-day check confirms the middle ground: compile a pure-Rust MySQL client to a component and compare queries per second with the native adapter.

#### Choosing an adapter: Spring-style auto-configuration

```toml
# darkspark.toml (each value can also come from the environment, e.g. DARKSPARK_VALKEY_URL)
[postgres]                       # required
url = "postgres://darkspark@postgres/darkspark"

[valkey]                         # present → the cache port auto-selects the valkey adapter
url = "redis://valkey:6379"

[s3]                             # present → blob port on, bundles move to S3
endpoint = "http://bucket:9000"
bucket = "darkspark"

[libsql]                         # present → sqlite port on
url = "http://libsql:8080"

[ports.email]                    # explicit choice of a vendor WASM adapter
adapter = "sendgrid-email@2"     # installed adapter name and version range
config = { api_key_secret = "SENDGRID_KEY", from = "apps@example.com" }
grants = { outbound = ["api.sendgrid.com:443"] }

[ports.ai]
adapter = "anthropic"
config = { api_key_env = "ANTHROPIC_API_KEY" }
```

Selection rules:

- **Auto-configuration:** a built-in adapter's config section switches it on for its port.
- **Explicit choice:** `[ports.<port>] adapter = …` names any installed adapter and overrides auto-configuration.
- **One adapter per port per deployment,** except `telemetry`, which fans out to every configured sink. Named instances (two caches, say) can come later if needed.

#### Installing vendor adapters across the cluster

Adapters are distributed the same way app bundles are, so they need no per-node setup:

- **Upload:** `POST /api/adapters` with the `.wasm` file and its manifest, or through the MCP tool `install_adapter`. The adapter is stored content-addressed in the blob store, or in Postgres without one. Every node fetches it lazily, as it does bundles.
- **Adapter manifest:** name, version, the port and version range it implements (`darkspark:cache@^1`), a config schema, and the capabilities it requests. The operator approves the capabilities when selecting it. The adapter gets nothing it didn't ask for and wasn't granted.
- **Activation:** select it in config, or with `PUT /api/ports/{port}`, and the nodes switch over one at a time. A failed health check during the switch rolls back to the previous adapter.
- **Sidecars** are deployed by the operator as containers (a compose service, or a pod sidecar) and registered by socket path.

#### Versioning and conformance

- **Port versions** follow semver. A minor version only adds; a major version can break, and the host can serve both majors during a migration.
- **Conformance kit:** each port has one, the same suite that keeps the built-in `postgres` and `valkey` cache adapters identical (section 4a). It's published so vendors can certify an adapter before shipping it: `darkspark adapter test cache ./memcached-cache.wasm`.
- **Discovery:** `GET /api/platform` and the MCP tool `platform_info` show each port, its active adapter and version, and health.

#### SQLite and concurrency

SQLite in WAL mode lets any number of readers run alongside one writer. Writes queue behind each other, but each takes microseconds, so one process sustains thousands of writes a second.

What it can't do is be written from three nodes at once. A file on shared storage corrupts. Cloudflare's D1 avoids that by giving each database a single primary that owns its writes, which is the per-object ownership this design rules out.

The built-in `libsql` adapter therefore uses a **libSQL server** (`sqld`, the open-source server behind Turso), with a database per app as a namespace. Every node talks to it over the network, which gives:

- **Reads:** any number of concurrent readers, from every node.
- **Writes:** serialised per database, not per platform. Apps don't contend with each other.
- **Contention:** the server sets a busy timeout, so a queued writer waits rather than fails. Apps are told to keep write transactions short and to group writes with `batch`.
- **Durability:** sqld's WAL. It can also replicate to S3 when a bucket is configured.

That's the D1 contract, without building ownership into DarkSpark. It also gives recast vOS apps a choice: stay on SQLite through this port, or port to `darkspark:sql` on Postgres.

#### Declaring and discovering features

- **Upgrades** keep the API and change the backend, so apps declare nothing.
- **Additions** are declared in the manifest:

  ```toml
  [requires]
  features = ["sqlite", "vector"]
  ```

  A deploy that needs a missing feature is rejected with a clear message ("this platform has no adapter for the sqlite port"). `require("darkspark:<module>")` without the declaration is also caught at deploy, by scanning the bundle.
- **Discovery for agents:** `platform_info` tells an agent which ports are available before it writes an app. The console shows a port's pages only when it has an adapter.
- **Health:** a configured service that's down makes the node unhealthy, rather than quietly falling back, so behaviour never changes underneath running apps.
- **Changing adapters:** nodes switch one at a time. Moving `cache` between adapters starts empty, which the cache contract allows. Moving bundles to S3 copies the stored revisions at startup.

### 7. Local and small installs

- **Development** is Docker Compose with Postgres, MinIO and three nodes behind an ingress, the same style as DarkSpark's celld stack (see POC), so multi-node behaviour is exercised every day.
- **Small installs**, including a future vOS homelab, can run one node with only Postgres, and add adapters (S3 via MinIO, Valkey, libSQL, …) as they need the features (section 6). Postgres is always the store, so there's never a SQLite variant to keep in step.

## Recasting vOS

vOS apps are already a Luau backend, a contract, a page and a manifest built by the Vite plugin.

- **Bundle:** `app-ref.json` becomes the uploaded bundle, and the page goes in `public/`.
- **Bus and tools:** they come from the shared core.
- **Storage:** apps move from local SQLite to their Postgres schema. Their SQL is small, but it needs porting from SQLite syntax to Postgres.
- **System apps:** Containers, Terminal and Processes need host access to one specific machine. They get an operator-granted **privileged** allowlist and are **pinned** to a named node. That's the one exception to "any node runs any app", and it only applies to the recast.
- **Host features:** the page↔backend bridge, the desktop shell and device pairing move into the shared core.

## Phases

| Phase | Scope | Outcome |
| --- | --- | --- |
| 0 | Shared core extracted; `darkspark-host`; Postgres and S3 storage; node heartbeat; upload, revision store, deploy propagation (`NOTIFY` and poll), rollback, swap fix; allowlist and budgets; REST + MCP; console port; three-node compose with lazy loading | hot deploy across a cluster, with rollback |
| 1 | Telemetry port with `postgres`, `otlp` and `stdout` sinks and `/metrics`; ingress and VM pools, `kv`, `sql`, `queue` with dead letters, `cache` (Valkey API on Postgres), `env`, cron, and every item in 4b; the port system from the start: every module behind its WIT port, with the Postgres default adapter and its conformance suite, plus auto-configuration and the **blob/s3** and **cache/valkey** adapters | the platform, usable |
| 2 | Built-in adapters: **sqlite** (libSQL), **vector** (pgvector), **ai**, **email**, **database**, **secrets** (`vault`), **queue** (`kafka`), **kv** (`valkey`), **sql** (Postgres-compatible), **egress** (`proxy`); adapter migration during a rolling switch; WASM component adapters with `install_adapter`, capability grants and the conformance kit; sidecar adapters | the Cloudflare-style extras, each switched on by config; vendors can add adapters without a host rebuild |
| 3 | vOS recast: privileged allowlist, node pinning, page bridge; apps move to Postgres or stay on SQLite through the sqlite port | one host for both |
| later, if asked for | streaming and WebSockets, Postgres partitioning | |

## Decisions

Made:

- **Postgres is the only datastore** (2026-12-02). Platform state, KV, queues, cron claims, logs and app SQL all live in it, with the bucket for bundles and app objects. No Valkey *service* in the POC: Postgres covers TTL KV, queues (`SKIP LOCKED`), cron claims (`ON CONFLICT`) and deploy notifications (`LISTEN/NOTIFY`), and one stateful service is simpler to run and back up.
- **The Valkey *API* is covered** (2026-12-02): `darkspark:cache` exposes a Valkey-compatible command subset backed by `UNLOGGED` Postgres tables, with a Valkey backend selectable by config and a conformance suite run against both (section 4a).
- **App SQL is a Postgres schema and role per app.** Apps write Postgres SQL, and vOS apps get ported off SQLite when they're recast.

Still open:

1. **Shared core with vOS or a fork of `vos-host`?** Extracting a shared core is recommended.
2. **Deploy consistency:** is the default "pointer flipped, nodes catch up within about a second" acceptable, with `?wait=all` for callers who need every node switched?
3. **Authoring:** Luau first-class with TypeScript compiled to Luau, or TypeScript only?
4. **Vendor adapter formats:** WASM components as the standard drop-in format, plus gRPC sidecars for native code, and no native `.so`/`.dll` loading (recommended)?

## POC

### Deployment: same style as DarkSpark on celld

One `compose.yaml`, run with `docker compose up -d --build --wait`, laid out like the current celld stack:

| Service | Image | Role | Published |
| --- | --- | --- | --- |
| `bucket` | MinIO (as today) | revision bundles and app buckets | private |
| `postgres` | Postgres 17 | platform state, KV, queues, cron claims, app SQL schemas, logs | private |
| `valkey` | Valkey 8, behind the `valkey` compose profile | when present, `darkspark:cache` runs on it (section 6) | private |
| `libsql` | `sqld`, behind the `sqlite` compose profile | when present, `darkspark:sqlite` appears (section 6) | private |
| `kafka` | Redpanda (single node, Kafka-compatible), behind the `kafka` compose profile | when present, the queue port moves onto it (section 6) | private |
| `node-a`, `node-b`, `node-c` | one `darkspark-host` image | identical nodes: ingress, VM pools, queue dispatcher, cron tick, REST, MCP and console | private |
| `ingress` | Caddy or nginx | round-robin over the three nodes, with health checks; no affinity | `127.0.0.1:8787` (apps), `127.0.0.1:3000` (API, MCP, console) |

- **Networks:** the same two as today. `fleet` is internal (nodes, bucket, Postgres); `ingress` is public.
- **Memory:** a ceiling per node, configurable like `CELLD_NODE_MEMORY` is now.
- **Health:** each node has a `/healthz` healthcheck. The ingress only routes to healthy nodes.
- **Dev variant:** `docker compose up bucket postgres node-a ingress` gives a single-node loop, like today's single-peer celld setup.
- **Optional services:** `docker compose --profile valkey up` adds Valkey. The nodes see `DARKSPARK_VALKEY_URL` and move `cache` onto it.
- **Failover test:** `docker compose kill -s SIGKILL node-a`, the same way `scripts/verify.mjs --failover` tests celld.

### Lazy loading from storage

No node preloads apps at startup. A node builds an app's VM only when a request (or a queue batch or cron occurrence it has claimed) arrives for that app:

1. **Resolve:** look up the app's active revision. Cache it in memory and invalidate it on the deploy `NOTIFY`, with the poll as a fallback.
2. **Fetch:** read the bundle `revisions/<sha256>` from the bucket into a local content-addressed cache on the node's volume. Skip this if it's already cached; bundles never change, so the cache never goes stale.
3. **Build:** create an allowlisted VM, run the bundle's top level (which registers `on_request`, `on_message`, `on_schedule`), and add the VM to the app's pool on this node.
4. **Serve:** dispatch the request. Concurrent first requests share one build, as vOS already does for interpreter start.
5. **Evict:** drop idle VMs after a quiet period, and the least recently used apps when the node nears its memory budget. The next request simply loads again.

On deploy, a node that has the app loaded builds the new revision in the background and swaps it with `take_over`. A node that doesn't have it does nothing until a request arrives. Rollback works the same way.

### What the POC proves

1. `docker compose up` brings up three nodes behind the ingress. The cluster page lists all three with no apps loaded.
2. Upload a bundle through the API or MCP. The first request loads it lazily on whichever node receives it, and a request to each node shows all three load it from the bucket on first touch.
3. Deploy a new revision. Loaded nodes swap within about a second (`?wait=all` confirms), and unloaded nodes pick it up on their first request. Rollback likewise.
4. An allowlisted engine with a time budget: a runaway handler is stopped without affecting other apps on the same node.
5. `darkspark:kv` and `darkspark:queue` on Postgres:
   - `SIGKILL` a node mid-batch and show no message is lost;
   - cron runs once per occurrence across three nodes.
6. Idle eviction: after the quiet period a node drops the VM, and the next request reloads it.
7. Config-driven features:
   - start without the bucket, and `GET /api/platform` reports no `bucket` feature;
   - a deploy that requires it is rejected;
   - add the bucket and restart the nodes, and the deploy succeeds;
   - start with the `valkey` profile, and the same app's `cache` calls run on Valkey with no code change;
   - start with the `kafka` profile, and the queue tests above (no message lost on a `SIGKILL`, retries with delay, dead-lettering and redrive) pass unchanged on the `kafka` adapter;
   - start with the `sqlite` profile, and run concurrent writers on all three nodes against one app's SQLite database: every write lands, reads stay concurrent, and write latency under contention is measured.

Measure:

- `darkspark:cache` on Postgres versus a Valkey container (added just for the benchmark): `get`, `set`, `incr` and `zadd` per second, to decide when deployments should switch;
- cold start: bucket fetch, VM build, first response;
- warm start from the local bundle cache;
- deploy-to-live time across three nodes;
- memory per VM;
- requests per second per node, and with all three behind the ingress;
- Postgres round trips per request.
