# NeoCloud

A platform for Luau apps, between Lambda and Workers: one binary that hot-deploys them onto the neoc VM, from a
laptop to a multi-node cluster.

- **hot deploy:** a deploy is live on every node in milliseconds, with revisions, rollback and preview URLs;
- **lazy loading:** a node builds an app's VMs from storage on its first request and unloads them when idle;
- **platform APIs** behind `require("neocloud:*")`: HTTP, KV, a Valkey-shaped cache, SQL, queues, cron, env;
- **a sandbox, encrypted secrets and per-app logs;**
- **ports with swappable adapters** (Valkey, Kafka, Luau telemetry adapters);
- **a console and MCP tools**, served by every node.

The `neocloud` binary carries everything: the node, the console (Svelte, shadcn-svelte, Vite), the app template,
and an embedded Postgres for a single node. Nodes are identical and share nothing but Postgres, so a cluster is
the same binary pointed at a shared database.

The product is specified in [`requirements/`](requirements/index.md).

See the [neoc and NeoCloud concept guides](../../_docs/README.md) for advice on tuning, performance, the VM environment, permissions, extensions and imports.

## Start

```sh
cargo install --path crates/neocloud      # or: bun run build (in crates/neocloud)
neocloud init my-app                      # from the hello template, bundled in the binary
neocloud dev my-app
```

`neocloud dev` starts a local node with an embedded Postgres in `./.neocloud`, deploys each app directory, prints its
URLs, redeploys on every save and streams the apps' logs into the terminal:

```
NeoCloud  v0.3.0 · dev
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
| `neocloud init <dir> [-t template]` | write a new app from a template bundled in the binary (`hello`) |
| `neocloud deploy [dir] [-l label]` | deploy an app directory; it is live on every node at once |
| `neocloud apps` | the apps and their live revisions |
| `neocloud apps rm <app> [--force]` | delete an app and everything it owns (exact authorized references block deletion unless `--force`) |
| `neocloud logs <app> [-f]` | an app's logs |
| `neocloud secret set\|list\|delete` | write-only secrets (the value from the argument or stdin) |
| `neocloud rollback <app> <revision> [--accept]` | make an earlier revision live again (held if it needs modules the app has lost; `--accept` grants them) |

The client commands talk to `--url` / `NEOCLOUD_URL` (default `http://127.0.0.1:8080`) with `--token` /
`NEOCLOUD_TOKEN`. Every `serve` flag also reads its `NEOCLOUD_*` variable (`neocloud serve --help` lists them). A
command that names an app takes its qualified name (`dev~notes`) for an app in a namespace, or its bare name with
`--namespace dev` / `NEOCLOUD_NAMESPACE` (see [Namespaces](#namespaces-production-and-development-on-one-node)).

### An app

An app is a directory: its `.luau` modules, everything under `public/` (static files, `public/index.html` at `/`) and
an optional `neocloud.json`:

```json
{
  "app": "my-app",
  "entry": "main.luau",
  "vars": { "GREETING": "hello" },
  "crons": ["*/5 * * * *"],
  "queues": { "jobs": { "max_retries": 3 } },
  "apis": ["neocloud:http", "neocloud:kv", "@neoc/json"]
}
```

`apis` lists exactly the modules the app `require`s. An app gets no module it hasn't declared and been granted (see
[Zero trust](#zero-trust-modules-an-app-may-use)).

**Several files.** An app `require`s its own Luau files by name, as Lua does (manual §5.3), from memory (no file system):
`require("util")` finds `util.luau` at the app's root, `require("lib.slug")` is `lib/slug.luau`, and a folder with
`init.luau` is a module. There is no special folder and nothing to configure: a file requires its neighbours the same way
the entry does. `package.path` starts as `./?.luau;./?.lua;./?/init.luau;./?/init.lua` (`./` is the app's root), or as the
node's `LUA_PATH` (a `;;` in it stands for that default), and an app may assign it. A module runs once per VM, however
often it is required, and a require cycle is an error. Files need no grant: they run in the sandbox and can use only what
the app was granted.

**What you can deploy.** `neocloud deploy <app>`, `POST /api/apps/<app>/deployments` and a catalog release all take the
same inputs, read by the `neoc-package` crate under one set of limits (64 MiB archive, 32 MiB of files, 2,000 entries,
links and hidden files, such as dot-files and `node_modules`, are silently dropped, not refused): a folder, a `.zip`, a `.tar.gz`, or a single bundle file (`neoc bundle main.luau -o app.luau`,
a runnable `.luau` whose header comment carries the manifest). Over the API send the package as the request body
(`curl --data-binary @app.zip -H 'content-type: application/zip' '…/deployments?grant_declared=true&label=v2'`); a JSON body
(`content-type: application/json`) is the deployment itself, as before. Native libraries can't be deployed; see
[Native modules](#native-modules).

### Namespaces: production and development on one node

A node can run several copies of the same apps side by side, each in its own **namespace**, so a development copy is
deployed directly without touching production. A namespace is 1–16 lowercase letters and digits, starting with a
letter. Apps not in a namespace are in the default namespace and keep their names, routes and data.

- **Qualified name.** An app in a namespace is `<namespace>~<app>` (`dev~notes`) wherever the control API, MCP or the
  command line takes an app: `neocloud deploy --namespace dev`, `neocloud logs dev~notes`,
  `POST /api/apps/dev~notes/deployments`. `/api/projects` lists every namespace's apps with `app` (the qualified name),
  `namespace` (empty for the default) and `name` (bare).
- **Nothing shared.** `dev~notes` has its own revisions, grants, secrets, variables, KV, cache, queues, cron, logs, SQL
  schema and login role, and catalog source. Deploying, rolling back, changing grants or deleting in one namespace
  leaves the others as they were.
- **Names an app writes are relative to its namespace.** In `dev`, `kv://apps/registry` is the registry of `dev~apps`,
  a share with `["agents"]` is a share with `dev~agents`, `"*"` is every app in `dev`, and `resource_allowlist`
  patterns name `dev`'s apps. An app can't reach another namespace. An app can't tell which namespace it runs in:
  `neocloud:node`'s `app()` is the bare name and nothing names the namespace.
- **Its own listener.** `neocloud serve --namespace-listen dev=127.0.0.1:8081` (repeatable, or
  `NEOCLOUD_NAMESPACE_LISTEN=dev=127.0.0.1:8081,qa=127.0.0.1:8082`) serves `dev`'s apps by their bare names:
  `/apps/<app>/…`, previews at `/apps/<app>@<revision>/…`, and `<app>.<domain>` host names, so the absolute links an app
  writes (`/apps/todos/`) stay in `dev`. That listener has no console, control API or MCP. On the main listener a
  namespaced app is at `/apps/dev~notes/…`. Give the listener the URL people reach it at with a third part,
  `dev=0.0.0.0:8081=https://dev.example.com`: a deploy's `preview` is then `https://dev.example.com/apps/notes@<revision>/`;
  without one it is the revision's host name at the port the listener is bound to (`http://<revision>.notes.<domain>:8081/`),
  and `/apps/dev~notes@<revision>/` on the main listener when `dev` has none. `/api/platform` lists each namespace's
  `port` and `url`, and the console opens a namespaced app there. Browsers share cookies across ports, so a namespace
  that must not share sessions with production needs a public URL with a host name of its own. `neocloud deploy <dir> --app dev~notes` deploys a folder to a namespaced app whatever its
  manifest names. Stopping the node lets requests in flight on every listener finish.
- **Upgrade every node first.** A node from before namespaces would run a namespaced app's queue and cron work with
  its resource names read in the default namespace, so finish a rolling upgrade before deploying into a namespace.
- **Postgres's limit.** The SQL role is `nc_app_` and the qualified name, so a deploy whose role (or a named database's,
  `nc_app_<app>.<database>`) would pass Postgres's 63 bytes is refused before anything is stored.

### The template

[`hello`](examples/hello), the template `neocloud init` writes, shows HTTP, KV with TTL, a queue with retries and dead
letters, cron, variables and secrets, and a static page. Every directory under `examples/` is embedded in the binary as
a template, so only things a user starts from belong there; test fixtures live with the spec in `spec/neocloud/fixtures/`.

## A cluster

```sh
cd crates/neocloud
bun run up                                # docker compose: Postgres, three nodes, nginx (builds the image here)
neocloud deploy examples/hello --url http://127.0.0.1:3100 --token dev-token
open http://127.0.0.1:8788/apps/hello/
open http://127.0.0.1:3100/console/       # API token: dev-token
```

| Service | Role |
| --- | --- |
| `postgres` | the platform store and every default adapter |
| `node` | the `neocloud` image (`neocloud serve`), scaled with `--scale node=N` |
| `ingress` | nginx round-robin with no affinity, re-resolving the nodes' addresses every 2 s. `:8788` apps; `:3100` API (`/api`), MCP (`/mcp`) and console (`/console/`) |

To swap adapters, set `NEOCLOUD_VALKEY_URL` (cache on Valkey) or `NEOCLOUD_KAFKA_BROKERS` (queue on Kafka or Redpanda)
before `docker compose up`; the nodes pass them through. One container with its embedded Postgres in a volume is
`docker run -v neocloud-data:/var/lib/neocloud -p 8080:8080 ghcr.io/flying-dice/neocloud`.

### Run a fleet

The images are published to the GitHub Container Registry, the default (Docker Hub mirrors them as `flyingdice/<image>` for GUIs
and tools that only source from Docker Hub): `ghcr.io/flying-dice/neocloud` and `ghcr.io/flying-dice/neoc` (tags: `latest`, `<version>`,
`<major>.<minor>`, and `edge` for the `develop` branch; linux/amd64 and linux/arm64). `compose.yaml` in this
directory uses them by default; `NEOCLOUD_IMAGE` picks another, and `up --build` builds from the checkout instead.

```sh
cd crates/neocloud
export NEOCLOUD_API_TOKEN=$(openssl rand -hex 16) NEOCLOUD_CLUSTER_KEY=$(openssl rand -hex 32) NEOCLOUD_POSTGRES_PASSWORD=$(openssl rand -hex 16)
docker compose pull
docker compose up -d --wait --scale node=3      # Postgres, three nodes, the ingress
docker compose up -d --wait --scale node=5      # scale up or down at any time
neocloud deploy examples/hello --url http://127.0.0.1:3100 --token "$NEOCLOUD_API_TOKEN"
curl http://127.0.0.1:8788/apps/hello/
```

Keep the cluster key: it encrypts the secrets and source tokens in Postgres, and every node needs the same one. A node
given no key and a shared database stores them as plain text and says so loudly at start. (A single node, with its own
embedded Postgres, makes a key on its first start and keeps it in `<data-dir>/cluster.key`; a node that joins its
database must be given that key.) Set the token and
password for anything beyond a laptop; `NEOCLOUD_BIND=0.0.0.0` publishes the ingress on every interface.
Ports: `NEOCLOUD_APPS_PORT` and `NEOCLOUD_API_PORT` (`0` picks a free one: `docker compose port ingress 3000`).

- **Upgrade, rolling.** `docker compose pull`, then recreate the nodes one at a time and wait for each to be healthy:
  for each container of `docker compose ps -q node`, `docker rm -f` it and run `docker compose up -d --wait --no-recreate
  --scale node=N` to start its replacement. (`docker compose up -d --wait` recreates them together and is fine when a
  few seconds of downtime are.) The ingress re-resolves `node`, so no restart of it is needed. Schema changes are
  applied by whichever node starts first, under an advisory lock.
- **Back up Postgres.** `docker compose exec -T postgres pg_dump -U neocloud -Fc neocloud > neocloud.dump`; restore with
  `pg_restore -U neocloud -d neocloud --clean` into a fresh stack. Keep the cluster key with the dump.
- **Another Postgres.** Set `NEOCLOUD_DATABASE_URL` on the nodes (and drop the `postgres` service). Without it a node
  runs an embedded Postgres in `/var/lib/neocloud`, which is what
  `docker run -v neocloud-data:/var/lib/neocloud -p 8080:8080 ghcr.io/flying-dice/neocloud` does.
- **An isolated stack** (tests): `COMPOSE_PROJECT_NAME=nc-test NEOCLOUD_APPS_PORT=0 NEOCLOUD_API_PORT=0 docker compose up -d --wait`,
  and `docker compose down -v` throws it away. A unique project name keeps containers, network and volumes apart.

The images are built by `.github/workflows/images.yml`, which pushes with the workflow's own `GITHUB_TOKEN`; no
secrets are needed.

### Checks

```sh
# from the repository root (set-up in spec/README.md)
spec/.venv/bin/pytest spec/neocloud -q     # the executable spec: every story's criteria against real nodes
spec/.venv/bin/pytest spec/neocloud/ui -q  # the console's GUI tests (Playwright) not yet moved to features
crates/neocloud/features/run.sh            # the Gherkin features, API and console (Karate v2, Java 21, Chrome)
# from crates/neocloud
bun run check                              # console typecheck, clippy, unit tests
bun run build-storybook                    # the console's Storybook
```

### Building

`cargo build -p neocloud` builds the console too when `bun` is on PATH (`build.rs` runs `bun run build` in
`console/` whenever its sources change) and embeds it; without bun it embeds an existing `console/dist`, or a page
saying how to build it. `bun run console` serves the console with hot reload against a node on `:8080`.
`--features embedded-postgres-bundled` also embeds the Postgres server, for machines without internet access.

## Writing an app: reference first

Payloads never become Lua tables. Each of these is a handle:

- the request (`req`);
- every JSON value: KV values, message bodies, SQL rows, cache maps and lists, which come back as `@neoc/json` handles onto one Rust-held document, with scalars as plain values;
- a queue message.

A table only exists when the script asks for one (`handle:to_table()`) or builds a small reply itself.

```lua
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local queue = require("neocloud:queue")
local json = require("@neoc/json")

http.on_request(function(req)                 -- req.method, req.path, req.query, req.node
  if req.method == "POST" then
    local order = req:json()                   -- one @neoc/json handle, not a table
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
- a `@neoc/json` handle (JSON);
- `http.response(status, body?, headers?)`;
- a small table of plain values;
- `nil` (204).

## The platform modules

| Module | API |
| --- | --- |
| `neocloud:http` | `on_request(fn(req))`; `response(status, body, headers)`; `Request`: `method`, `path`, `query`, `node`, `header(name)`, `param(name)`, `text()`, `json()`, `length()` |
| `neocloud:kv` | `get(key)`, `put(key, value, { ttl })`, `delete(key)`, `list({ prefix, limit })`; `bind(name)`: a bound namespace with the same calls |
| `neocloud:cache` | Valkey-shaped:<br>• strings and counters: `get`, `set` (`ex`/`px`/`nx`/`xx`/`get`), `del`, `exists`, `incr`, `decr`<br>• expiry: `expire`, `ttl`<br>• hashes: `hset`, `hget`, `hdel`, `hgetall`, `hincrby`<br>• sorted sets: `zadd`, `zscore`, `zrem`, `zcard`, `zrange`, `zrangebyscore`<br>• helpers: `lock`, `unlock`, `rate_limit` |
| `neocloud:sql` | `query(sql, params)` (rows as one handle), `exec(sql, params)` (rows changed), `batch({ {sql, params, rows} })` (one transaction); the app's own schema and role; `bind(name)`: a bound database with the same calls |
| `neocloud:queue` | `send(name, body, { delay })` (a delay is 0 to 86,400 s; more is refused), `on_message(name, fn(message))`; `bind(name)`: a bound queue to `send(body, { delay })` to |
| `neocloud:cron` | `on_schedule(fn(cron, scheduled_time))` for the bundle's `crons` |
| `neocloud:env` | `get(name)`: variables, then secrets |
| `neocloud:node` | `name()`, `app()` (the bare name, never the namespace), `revision()` |

Each is available only when granted (the manifest's `apis` is the request for that grant). Each is also named `@neocloud/<name>`
(`require("@neocloud/http")`, `"apis": ["@neocloud/http"]`): the two spellings are one module, so a grant, a declaration
or a `require` by either counts for both, and a manifest listing both is refused as a duplicate. A name under
`@neocloud/` that is not in this table is refused naming it. Views and stored grants still show the `neocloud:` form
until [NEOC-751](https://flying-dice.atlassian.net/browse/NEOC-751) reaches storage
([decision 041](requirements/decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)).

Apps can also be offered these neoc modules:

- `@neoc/collections`, `@neoc/io`, `@neoc/path`, `@neoc/task`, `@neoc/time`;
- the rest of the gap-fillers (formerly `lib:*`), except `@neoc/test`, `@neoc/compile`, `@neoc/tempfile`, `@neoc/vcr`,
  `@neoc/archive` and `@neoc/glob`.

A format or protocol neoc does not carry (TOML, YAML, XML, JSON Schema and the like) will be a native module an app
carries in its `.app.ntar`, granted by the operator (see [Native modules](#native-modules)).

One of Lute's native modules is offered, and only in part: `@lute/crypto` gives an app `crypto.digest` and
`crypto.hash` (`sha256`, `sha512`, `sha1`, `md5`, `blake2b256`) in a read-only table, with no `secretbox` and no
`password`. `password.hash` is Argon2id at libsodium's sensitive cost, 1 GiB and four passes in native code, which the
VM's memory limit and time budget cannot bound; `@neoc/crypto` serves apps that need encryption. No other `@lute/*`
module is offered (`@lute/process`, `@lute/fs`, `@lute/net`, `@lute/vm`, `@lute/luau`, `@lute/io`, `@lute/task`,
`@lute/time`, `@lute/system`):

```luau
local crypto = require("@lute/crypto")
local hex = require("@neoc/hex")
local http = require("@neocloud/http")
http.on_request(function()
	return http.response(200, hex.encode(crypto.digest(crypto.hash.sha256, "abc"))) -- ba7816bf…15ad
end)
```

Every module, platform, neoc or Lute, must be granted before an app can `require` it: the grant alone decides, and `apis` is
the request for it (a granted module works even when undeclared, a declared one that is not granted is pending and
fails; see [Zero trust](#zero-trust-modules-an-app-may-use)). The scope of `@neoc/`, `@neocloud/` and `@lute/` is read in
any case, as Luau reads an alias (`@LUTE/crypto` is `@lute/crypto`), and every spelling needs the same grant. Apps are never
offered the filesystem, processes, raw sockets or the host environment.

## Zero trust: modules an app may use

An app's VM starts with **no modules**. It can `require` only what it declares in `neocloud.json` and has been
granted; the rest fails at the `require`:

```
<module> isn't granted to <app>: declare it in neocloud.json "apis" and grant it (console: Environment)
```

- **Declaring.** `"apis": ["neocloud:http", "neocloud:kv", "@neoc/json"]`: the modules the code requires, nothing
  extra. A module NeoCloud doesn't offer (`@neoc/compile`, `@neoc/fs`), or one listed twice, is refused at deploy.
- **Granting.** A grant belongs to the app and outlives its revisions. What decides whether a `require` works is the
  grant alone: a granted module works even if the manifest never declares it, and a declared module that isn't granted
  is `pending` and fails. Declaring is how an app asks; granting is the decision. The console's Environment page lists the
  app's modules (granted ones, and requested ones waiting for a grant); *Add module* opens a search dialog of the
  modules it doesn't have, and removing one asks for confirmation. Under the list, a history shows every grant and
  revoke with who or what made it (`console`, `cli`, `dev`, `mcp`, or `install` for an accepted release). The API is
  `GET|PUT|POST /api/apps/<app>/grants`, `POST|DELETE /api/apps/<app>/grants/<module>` (`?by=cli` names the caller) and
  `GET /api/apps/<app>/grants-history`; MCP has `list_grants`, `grant_module`, `revoke_module` and `grant_history`, and
  records its changes as `mcp`.
- **Catalog installs** (releases): a release that declares the same modules as the grants, or fewer, deploys as
  usual. One that declares more is held as `needs-approval` until a person accepts it (the Releases page, or
  `POST /api/apps/<app>/source/releases/<tag>/accept`, or MCP `accept_release`); accepting sets the app's grants to
  exactly the modules that release declares (a module the app had and the release no longer declares is revoked) and
  deploys. Nothing a release says grants itself. Only the newest held release waits: when a newer release is held, an
  older held one becomes `superseded`, which a person can still deploy by hand.
- **Rollbacks.** A rollback to a revision that needs a module the app has since lost (declared in its `apis`, or
  required by its code) is held like a release: the live revision keeps serving, the Deployments page shows the
  revision as held with the modules it needs and an *Accept and roll back* action, and the answer is `held: true`. Accepting
  (`POST /api/apps/<app>/rollback` with `accept: true`, `neocloud rollback --accept`, MCP `rollback_app` with `accept`)
  grants those modules (it adds them; it removes none) and rolls back. Any later deploy or rollback drops the held one.
- **Direct deploys** (CLI, API, MCP, console editor): the manifest is a request. `POST /api/apps/<app>/deployments`
  takes `grant` (a list of modules) or `grant_declared` (true: everything declared); the response has `granted` and
  `pending`. Without either, new modules wait in `pending` and the app runs without them.
- **CLI.** `neocloud deploy --grant-declared` grants what the app declares; without it, on a terminal, deploy asks;
  otherwise it leaves them pending. `neocloud dev` grants everything declared.
- **Migration.** Apps that existed before grants were granted once, by scanning their code for literal `require`s.

## Native modules

A native module reaches an app in one way: inside the app's own sealed `.app.ntar`
([decision 042](requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md),
[story 040](requirements/stories/040-deploy-a-sealed-app.md), [decision 040](requirements/decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).
A node reads no `LUA_CPATH` (set, it logs once that it is not read), offers no native module of its own and has no
global search path:

- **Deploying.** `neocloud deploy <name>-<version>-<target>.app.ntar [--app <name>] [--grant a,b] [--grant-declared]`,
  or `POST /api/apps/<app>/deployments` with the archive as the body (`?format=ntar`, content type
  `application/vnd.neoc.app+ntar`, or recognised by its `ntar.json`; `?grant=a,b`, `?grant_declared=true`, `?label=`,
  `?granted_by=`). The node admits it before any of the app runs: the archive's own checks, then this node's target and
  native ABI, that each built-in module it requires is one NeoCloud offers, and that every name it asks to be granted is
  an offered module or a native library it carries. A refusal is a 400 saying `refused before any of the app ran` with
  every cause, and stores nothing. The archive (`.gz` or not, stored as the canonical tar) is kept with the revision;
  every node loads it, proven against the digest the revision records, and admits it again for itself. A `neocloud.json`
  inside it gives the revision its crons, queues, variables, resources and `apis`.
- **Granting.** A library is granted by the name of its file without extension (`native/hyper.so` is `hyper`):
  `POST /api/apps/<app>/grants/hyper`, or `--grant hyper` at deploy. A deploy grants nothing unless asked. Only
  a name the app's live revision carries can be granted, and only that app loads it; revoking takes it away. An app that
  carries the library but is not granted it, and an app that carries none, cannot load it.
- **What an app reaches.** Its files and its `.luaurc` aliases, in memory. A native library loads through an alias or a
  relative path of its own archive (`require("@hyper")`); `package.loadlib` opens nothing but the app's own
  granted libraries. A `.so`, `.dylib` or `.dll` in a folder, `.zip`, `.tar.gz` or bundle is still refused at deploy
  (*carries none*).
- **Targets.** A node admits archives sealed for its own target (`linux_x64`, `linux_arm64`, `macos_arm64`,
  `windows_x64`); Windows takes pure-Luau apps only (decision 009). A cluster of mixed targets serves a sealed app only on
  nodes of its target; the others log why they refused it.

A native module runs with the process's full power, so granting one is the operator's decision, per app. The library's
own load-time code runs when it is first required (its ABI, format and linkage are checked before it is opened).
A `neocloud.json` inside the archive gives the revision its crons, queues, variables, resources, `resource_allowlist` and
exports (`neoc build` has to carry it). A `public/` file that is not text, a PNG say, is served as its exact bytes with
its content type. `@std` is reserved (Lute's embedded library is not offered to apps); an app's own `@batteries` alias
works. Not covered: MCP's `deploy_app`, the catalog's releases and the console take only the package forms above.

## Resource URIs and exports

In `provider/neocloud.json`, the provider declares each resource and who may access it.

```json
{
  "resources": {
    "kv": { "registry": { "share": "*" } },
    "sql": { "ledger": { "share": ["consumer"], "access": "read" } }
  },
  "queues": { "jobs": { "share": ["consumer"] } },
  "exports": { "tools_ping": { "share": ["consumer"] } }
}
```

The provider returns its flat export table from its entry file.

```luau
return {
  tools_ping = function(name)
    return "Hello, " .. name
  end,
}
```

In `consumer/neocloud.json`, the consumer allowlists the URIs it may import.

```json
{
  "resource_allowlist": [
    "kv://provider/registry",
    "sql://provider/ledger",
    "queue://provider/jobs",
    "ipc://*/tools_*"
  ]
}
```

```luau
require("kv://provider/registry"):put("consumer", { title = "Consumer", url = "/apps/consumer/" })
local rows = require("sql://provider/ledger"):query("SELECT sum(amount) FROM entries")
require("queue://provider/jobs"):send({ task = "reindex" })
local message = require("ipc://provider/tools_ping")("Ada")
```

- A URI names its provider app and one resource. Use `kv://<app>/@default` and `sql://<app>/@default` for the app's default storage.
- App names in URIs, shares and allowlist patterns are bare and mean apps of the writer's own namespace; a share never reaches another namespace (see [Namespaces](#namespaces-production-and-development-on-one-node)).
- A resource is private until its provider declares `share` as `"*"` or a list of apps. KV and SQL support `"access": "read"`. Postgres enforces read-only SQL queries. The queue owner consumes its messages.
- `*` matches any sequence within one segment and `?` matches one character. The allowlist may cover providers added later. Use a concrete URI with `require`.
- Each cross-app use checks the provider's active sharing policy. A retained handle or function loses access after revocation or removal.
- IPC runs in the provider's sandbox. Cross-app calls take JSON-compatible arguments and return scalars and JSON handles. Discovery and tool conventions belong to application code.
- Overview lists declared resources, exports and the allowlist. To migrate a deployment, replace each named binding and its `*.bind` call with an allowlisted URI and `require`.

## Sandbox and budgets

| Limit | Default | Setting |
| --- | --- | --- |
| Time per call: Luau's interrupt stops busy code, and a timeout abandons a call stuck waiting | 10 s (`compose.yaml` sets 5 s) | `NEOCLOUD_CALL_BUDGET_MS` |
| Heap per VM | 64 MiB | `NEOCLOUD_VM_MEMORY_MB` |
| VMs per app per node | 2 | `NEOCLOUD_POOL_SIZE` |
| Idle time before an app is unloaded | 120 s | `NEOCLOUD_IDLE_EVICT_SECS` |
| Bundle size | 8 MiB | |

For an I/O-bound HTTP app, set `"http_concurrency": 8` in its
`neocloud.json` to allow up to eight admitted requests per VM. Values from
1 to 32 are supported. Existing manifests use one. With a value above one,
handlers share their app VM and can interleave across suspensions, including
cooperative scheduler yields. Keep per-request data local, initialize shared
modules at startup, and use atomic backing-store operations for shared
updates. Each request has its own deadline. Queue, cron and export handlers
retain exclusive access to the VM.

`@neoc/http.fetch` can reuse an HTTP/1.1 connection after its response body
has been fully read. Each VM keeps up to 32 idle connections. Reuse requires
the same origin and idle timeout. Requests with a custom CA open a fresh
connection. Cancelling or abandoning an unread body closes its connection.

## Ports and adapters

| Port | Default | Other adapters |
| --- | --- | --- |
| `kv`, `sql` | Postgres | — |
| `cache` | Postgres (`UNLOGGED` tables) | Valkey (`NEOCLOUD_VALKEY_URL`), checked by the conformance suite |
| `queue` | Postgres (`SKIP LOCKED`) | Kafka or Redpanda (`NEOCLOUD_KAFKA_BROKERS`). Delay tiers; partition leases and offsets kept in Postgres |
| `secrets` | Postgres, ChaCha20-Poly1305 under `NEOCLOUD_CLUSTER_KEY` | — |
| `telemetry` | Postgres (the `logs` table) | stdout (`NEOCLOUD_TELEMETRY_STDOUT=1`); **Luau adapters** |
| `source` | GitHub Releases and GitLab Releases, side by side; each app's host and token are entered with it in the dashboard | any versioned store of archives: S3 is the next adapter |

`GET /api/platform` and the MCP tool `platform_info` report the active adapters.

## The catalog: apps from release archives

With a release source configured for `hello`, run `neocloud install hello` to deploy its newest stable release or see which modules need approval. To install a dependency, run `neocloud install <package> --app hello` from the local app project with the matching `neoc` installed. [Scaffold, develop and release an app](../../_docs/packages/neocloud.md)


Apps can be installed from releases on GitHub or GitLab (public or self-hosted) and kept in step with them. Publish a
target-specific sealed `.app.ntar` or `.app.ntar.gz` with `neoc build`, or publish the app's directory as a `.tar.gz` or
`.zip` asset or a `.luau` bundle file. The publishing pipeline runs independently of NeoCloud.

### Release archives and source settings

For a sealed archive, set an asset pattern that matches just the artifact for the node's target, such as
`my-app-*-linux_x64.app.ntar`. The node checks the seal, target, ABI and module declarations before storing the
archive with the revision. Its binary public assets are available through the app's normal URLs. Preview and held
releases leave grants as they are until an operator accepts the release. Publish a new release tag when moving an
existing project to a different archive format. The catalog reuses a revision it already built for a release tag.

For an ordinary text archive, package the app's directory with `neocloud.json` at its root, either directly or under
one top directory. A blank asset pattern keeps this archive selection.

```sh
tar czf my-app-1.2.0.tar.gz -C my-app .        # or: tar czf my-app-1.2.0.tar.gz my-app
```

```json
{ "name": "My app", "version": "1.2.0", "description": "What the app does",
  "entry": "main.luau", "vars": { "GREETING": "hello" }, "crons": [], "queues": {} }
```

`name`, `version` and `description` are for the catalog; the rest is the app format above, including `apis`: a
release that declares modules beyond the app's grants waits as `needs-approval` until accepted. One release can carry
archives for several apps (`my-app-1.2.0.tar.gz`, `hello-1.2.0.tar.gz`), so one repository can publish many apps.

**In the dashboard**, everything about where an app comes from belongs to the app; the platform keeps no shared
accounts and the node needs no configuration:

1. **Projects → Add project → GitHub Releases or GitLab Releases:**
   - an app name and the host: empty for github.com or gitlab.com, or your own URL
     (GitHub Enterprise, self-managed GitLab);
   - the repository or project (a name or its URL);
   - a token for private ones (GitHub: read access to contents; GitLab: `read_api`, such as a project access token);
   - an asset pattern when releases carry several archives (`my-app-*.tar.gz`);
   - whether to deploy new releases automatically.

   The token is checked with the host and the location read before anything is stored. The token is sealed under
   the cluster key, never shown again, and serves only that app.
2. **The app's Releases page:**
   - the synced releases, each as release → archive → revision, with its status (available, deployed, preview,
     failed with the reason, needs approval, superseded, no archive) and Deploy, Preview or Accept;
   - the auto-deploy switch, the asset pattern, "Sync now" and the webhook;
   - **Change source:** the host, repository and token. Saving without a token keeps the stored one; a new host needs
     it given again, so a token never follows an app to another host.

**Rollout.** With auto-deploy on, the newest release goes live as soon as it is synced and newer prereleases become
previews (`/apps/<app>@<revision>/`). With it off, nothing goes live by itself: the project card and the Releases
page show the newer version, and you pick it. A release built before (a preview, or an earlier version) goes live
again without a download. A failed release leaves the live one alone. GitLab has no prerelease flag, so an upcoming
release or a semver prerelease tag (`v1.2.0-rc.1`) counts as one.

**Sync.** Each app has a webhook: a secret URL (`/api/webhooks/<app>/<token>`) whose deliveries only start a fetch. Nothing
in a delivery is read, so it works the same from GitHub (the Releases event), GitLab (release events), or a CI job's
`curl -X POST` after publishing; a burst of deliveries makes at most one fetch now and one after the burst. Every node also syncs each app every `NEOCLOUD_SOURCE_POLL_SECS` (60),
with `ETag`s so an unchanged repository costs no rate limit, and each app is synced by one node. A release is claimed
before it is built, so two nodes never build it twice.

**The app's log** shows each step, from the node that did it: a release found, its archive downloaded (with its size),
the deploy, the load on each node, and a release that couldn't be deployed or a fetch that started failing (once, not
on every poll). Deploys, rollbacks, dead letters and failed cron runs of any app are logged the same way.

**Tokens stay on their host.** An app's token is sent only to its own host's origin: a download that
redirects elsewhere (GitHub's storage) or an asset link on another host gets no token.

**The port.** Everything that differs between hosts is behind `SourcePort` (`crates/source/`, the port itself in `crates/ports/`): checking a host and token,
reading a location's releases, and downloading an asset. Webhooks need nothing from a host: they only start a fetch. The catalog (`crates/source/src/catalog/`) never names a host, so an S3 bucket of versioned archives is one more adapter.

API: `GET /api/sources`, `PUT|GET|DELETE /api/apps/{app}/source`, `POST /api/apps/{app}/source/sync`,
`POST /api/apps/{app}/source/releases/{tag}/deploy|preview|accept`. MCP: `catalog_app`, `sync_releases`, `deploy_release`, `accept_release`.

## Luau adapters

An adapter is a Luau script on its own sandboxed neoc VM, installed through `POST /api/adapters`, MCP or the console. It is stored in Postgres and loaded by every node. Telemetry is the first adapter-capable port.

```lua
local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")      -- the config is a handle too

return {
  export_batch = function(batch)               -- one @neoc/json array handle
    local response = adapter.request("POST", url, batch)   -- sent from the handle; granted hosts only
    if response.status >= 300 then error("webhook answered " .. response.status) end
  end,
}
```

What an adapter can reach:

- **Network:** only through `adapter.request`, and only to the hosts in its `grants`; `@neoc/http` isn't offered.
- **Limits:** a 10 s budget and a 64 MiB heap.
- **Feedback loops:** `config.exclude_apps` keeps a sink's own destination app out of its batches, so a webhook back to the platform can't feed on itself.

See `adapters/webhook.luau`. Native modules for adapters come later.

## Control API, MCP and console

- **Control API:** `/api/*`, with `Authorization: Bearer $NEOCLOUD_API_TOKEN` (none needed when it isn't set).
  `{app}` is an app's name, or `<namespace>~<app>` for an app in a namespace (MCP's `app` argument too).
  - apps, deployments, revision bundles, rollback, and `DELETE /api/apps/{app}[?force=true]`, which removes an app
    with its revisions, grants, secrets, logs, KV, SQL schema and login, queues, cache and release source. Exact authorized references block deletion unless forced;
  - module grants and their history (`/api/apps/{app}/grants`, `/api/apps/{app}/grants-history`);
  - secrets, KV inspection and deletion (`DELETE /api/apps/{app}/kv/{key}[?namespace=]`), an SQL runner, logs;
  - queues, test sends, dead letters and redrive;
  - invoke;
  - adapters, platform and cluster status;
  - project summaries (`/api/projects`) and templates (`/api/templates`, `POST /api/apps/{app}/init`).
- **MCP:** `/mcp`, Streamable HTTP with the same token. 36 tools: `platform_info`, `cluster_status`, `list_apps`, `list_projects`, `init_app`, `delete_app`, `list_revisions`, `get_revision`, `deploy_app`, `rollback_app`, `invoke_app`, `read_logs`, `add_source`, `remove_source`, `catalog_app`, `sync_releases`, `deploy_release`, `accept_release`, `list_grants`, `set_grants`, `grant_module`, `revoke_module`, `grant_history`, `list_secrets`, `set_secret`, `delete_secret`, `kv_list`, `kv_delete`, `sql`, `send_queue_message`, `queue_status`, `redrive_dead_letters`, `list_adapters`, `install_adapter`, `set_adapter_active`, `remove_adapter`. A tool that changes something names the app in its answer.
- **Console:** `/console/` on every node (the root redirects there), embedded in the binary:
  - projects: the cluster's nodes, a card per app with what it holds and its namespace, new projects from a template
    (a namespaced app's pages are at `#/p/<namespace>~<app>`);
  - per app: overview with a request runner, a code editor that deploys, deployments with previews and rollback,
    environment (variables, secrets and module grants), key-value, an SQL runner, queues with dead letters, live logs;
  - cluster (nodes, loaded apps, ports, limits) and adapters;
  - settings: theme, accent colour and corner radius.

## How the core works

| Concept | Mechanism | Where |
| --- | --- | --- |
| Hot deploy | bundle stored and active pointer flipped in one transaction, announced with `pg_notify`; loaded nodes swap pools, requests in flight finish on the old one; a revision that fails to load leaves the old pool serving (the app's log says so) | `crates/store`, `crates/runtime` `on_announce` |
| Lazy loading | first request: active revision, bundle from the local cache or Postgres, build the VM pool; concurrent first requests share one build | `crates/runtime` `get` |
| Previews | `/apps/<app>@<revision>/…` or `<revision>.<app>.<domain>` loads any stored revision on its own key | `crates/runtime` `preview` |
| Queues | `FOR UPDATE SKIP LOCKED` with a visibility timeout (Postgres), or partition leases (Kafka); at-least-once | `crates/store` `queue.rs`, `crates/adapter-kafka`, `crates/runtime` `workers.rs` |
| Cron | every node claims each occurrence with `INSERT … ON CONFLICT DO NOTHING` | `crates/runtime` `workers.rs` |
| Logs | batched writes to Postgres, fanned out to the telemetry sinks | `crates/store` `logs.rs`, `crates/adapter-telemetry` |

### Code layout

NeoCloud is a binary and ten library crates under `crates/`, arranged as ports and adapters. Dependencies point
inward: the domain depends on nothing of ours, the ports on the domain's types only, adapters on the ports, services
on the ports and the store, and only the binary chooses the adapters (the `--valkey-url` and `--kafka-brokers` switch).

| Crate | Holds | Depends on |
| --- | --- | --- |
| `neocloud` (this directory) | `main`, the CLI, flags and environment (`config.rs`), the embedded Postgres, the embedded console and templates; wires the adapters into the services | everything below |
| `neocloud-domain` | the app bundle format and validation, binding rules, cron schedules, sealing. No I/O | none |
| `neocloud-ports` | the traits: `KvPort`, `QueuePort`, `CachePort`, `SqlPort`, `SourcePort`, the `Logs` handle, `AdapterValidator` | none |
| `neocloud-store` | the platform store (schema, revisions, secrets, nodes) and the Postgres adapters of kv, queue, cache, sql and logs | domain, ports |
| `neocloud-adapter-valkey` | the cache port on Valkey | ports |
| `neocloud-adapter-kafka` | the queue port on Kafka (leases and offsets in Postgres, dead letters through the injected Postgres queue) | ports |
| `neocloud-adapter-telemetry` | Luau telemetry adapters on sandboxed VMs | ports, sandbox, store |
| `neocloud-sandbox` | one app VM, the allowlist, budgets, and the `neocloud:*` modules | domain, ports |
| `neocloud-runtime` | VM pools, hot swap, previews, deploy and rollback, the workers (LISTEN/NOTIFY, queue dispatch, cron, sweeps) | domain, ports, store, sandbox |
| `neocloud-source` | GitHub and GitLab release adapters and the catalog service | domain, ports, store, runtime |
| `neocloud-api` | the axum control API, webhooks, MCP, app routing and the console's files. `ops.rs` holds each operation once; the REST handlers (`apps`, `data`, `catalog`, `adapters`, `cluster`) and the MCP tools (`mcp.rs`) are thin adapters over it, and `errors.rs` maps every failure to a status. The console and templates come in through its `Assets` trait, its own settings (token, console directory) through `ApiSettings` | domain, ports, store, sandbox, runtime, source |

Known exception to "services depend only on ports": the services take the concrete `Store` (Postgres is the one
required dependency); `neocloud-adapter-telemetry` reaches the `adapters` table through the `AdapterRegistry` port
the store implements, and runs the sandbox.

Each app's SQL runs on its own Postgres login role (named from the app, its password derived from a random platform secret kept sealed in the store),
with its own schema, no role memberships and no grant on the platform's tables.

## Performance diagnostics

Trace a slow request, sample native stacks or investigate VM contention using the [operator guide](benchmarks/diagnostics/README.md).

## Not yet

- native modules for apps and adapters (in an app's `.app.ntar`, NEOC-768);
- more adapter-capable ports;
- streaming responses and WebSockets;
- multi-tenant auth;
- an egress policy for apps' own `@neoc/http`.
