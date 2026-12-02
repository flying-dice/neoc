@AGENTS.md

# Handover: NeoCloud (`crates/neocloud`), state at 2 December 2026

`crates/neocloud` is **NeoCloud**: one binary that hot-deploys
Luau apps onto the neoc VM, from a laptop to a multi-node cluster. Positioning: between Lambda and Cloudflare Workers.
It began as a spike of "DarkSpark on neoc"; DarkSpark itself is a separate repo (`~/Projects/celld-test`,
`git@github.com:flying-dice/DarkSpark.git`) that runs JS Workers on celld.

It is merged into `develop` (built on the `feat/neocloud` branch, since deleted). The workspace root `Cargo.toml`
lists the crate and adds `[profile.release-neocloud]`. NeoCloud commits are made as
`fd-shockwave-bot <shockwave@flying-dice.com>`, only when the user asks.

`crates/neocloud/README.md` is the user-facing manual: the command line, the app format, the platform modules,
ports and adapters, and how the core works. Read it first. This file holds what the README doesn't: the decisions,
how to verify a change, the traps found so far, and what remains before rc1.

## The decisions the user has made

- **Runtime:** the neoc Luau VM, not V8 isolates. Platform APIs live behind `require("neocloud:*")`, not in neoc's
  `lib:`/`vm`.
- **Reference first:** payloads never become Lua tables. Requests, messages, KV values, SQL rows and cache maps reach
  scripts as `lib:json` handles onto one Rust-held document. An app builds replies with `json.object()` /
  `json.array()`, or lets Postgres build the whole document. The notes example does the latter.
- **Scope:** no Durable Objects; KV instead. Don't inherit complexity. The cheap things are in: secrets, vars, cron,
  queues. Multi-node is a must.
- **Postgres for everything** in the vanilla build: KV, cache (`UNLOGGED` tables), SQL (a schema and role per app),
  queues (`SKIP LOCKED`), secrets (ChaCha20-Poly1305 under the cluster key), logs, bundles.
- **Ports and adapters, configured like Spring:**
  - `--valkey-url` moves `cache` onto Valkey;
  - `--kafka-brokers` moves `queue` onto Kafka;
  - telemetry takes **Luau adapters only**. The adapter runtime is neoc plus cpath; native modules come later, and
    the WASM adapters were dropped.
- **Disabling neoc APIs:** needed eventually, not now. The app allowlist lives in `vm.rs` (`OFFERED`).
- **Rename and console:** the product was renamed to **neocloud**. The console is **Svelte 5 + shadcn-svelte (vega
  preset) + Vite + Tailwind 4**, with DarkSpark's logo, styling and UX copied on purpose.
- **Single node:** runs with **no external Postgres**: `postgresql_embedded` starts the real server as a child
  process. PGlite was rejected because it is WASM for JS, single-connection, and has no usable Rust bindings.

## Layout

```
crates/neocloud/
  src/main.rs        process setup, serve(): store → adapters → Platform → workers → axum
  src/cli.rs         clap commands: serve (default), dev, init, deploy, apps, logs, secret, rollback
  src/config.rs      NodeArgs: every flag also reads NEOCLOUD_*; empty string = unset; default listen 127.0.0.1:8080
  src/embedded.rs    embedded Postgres (server binaries in ~/.neocloud/postgres-server or NEOCLOUD_POSTGRES_DIR)
  src/assets.rs      rust-embed: console/dist (the console) and examples/ (the `init` templates)
  src/api.rs         control API /api/*, /mcp, /console/*, /healthz, apps at /apps/<app>[@rev]/ and host routing
  src/mcp.rs         17 MCP tools over stateless JSON-RPC
  src/modules.rs     the neocloud:* mlua-ir modules (http, kv, cache, sql, queue, cron, env, node)
  src/vm.rs          sandboxed engine (module allowlist, interrupt deadline, memory cap), Vm load/handle/deliver
  src/runtime.rs     lazy per-app VM pools, hot swap on announce, previews (app@rev), idle eviction
  src/workers.rs     LISTEN/NOTIFY, refresh poll, heartbeat, queue dispatch, cron claims, sweeps
  src/store.rs       schema (advisory lock 4242), deploy/rollback/announce, secrets, nodes, projects summary
  src/ports.rs cache.rs sql.rs kafka.rs telemetry.rs logs.rs sealed.rs bundle.rs cron.rs
  build.rs           builds console/ with bun when its sources change (NEOCLOUD_SKIP_CONSOLE_BUILD=1 skips)
  console/           Svelte app; src/lib/{api,route.svelte,poll.svelte,settings.svelte,active.svelte}.ts, pages/
  examples/          hello, notes (Framework7, from DarkSpark's ipad-notes), platform, collector, conformance
  adapters/webhook.luau
  scripts/           poc.ts, mvp.ts, conformance.ts (+ conformance.golden.json), deploy.ts (used by the scripts)
  compose.yaml       Postgres + node-a/b/c + nginx (ports 8788 apps, 3100 API/console), project `neocloud`
  compose.single.yaml  one container with its embedded Postgres (project `neocloud-single`)
  compose.valkey.yaml, compose.kafka.yaml   adapter overrides
  Dockerfile         bun console stage → cargo (release-neocloud profile) → debian-slim, CMD ["serve"]
  package.json       bun run dev | console | build | check | test | test:single | up | down
```

## How to verify a change

Iterate on the crate alone (`cargo check -p neocloud`, `NEOCLOUD_SKIP_CONSOLE_BUILD=1` to skip the console build).
Before calling it done, run these from `crates/neocloud`:

| What | Command | Last result |
| --- | --- | --- |
| Rust | `cargo clippy -p neocloud --all-targets`, `cargo test -p neocloud` | no errors; 2 tests pass; ~30 pedantic warnings |
| Console | `bun run --cwd console check` | 0 errors, 0 warnings |
| Cluster | `bun run up`, then `bun scripts/poc.ts --failover --cron`, `bun scripts/mvp.ts`, `bun scripts/conformance.ts` | all pass |
| Valkey | `docker compose -f compose.yaml -f compose.valkey.yaml up -d --wait`, `bun scripts/conformance.ts` | 44 commands conform |
| Kafka | `… -f compose.kafka.yaml up -d --wait`, `poc.ts --failover`, `mvp.ts` | all pass |
| Single | `bun run up:single`, `NEOCLOUD_SINGLE=1 bun scripts/mvp.ts` | all pass |
| Local | `cargo run -p neocloud -- dev examples/hello examples/notes` | console on :8080/console/ |

Rules for these runs:

- Templates and the console are compiled into the binary, so **rebuild the image** (`docker compose up -d --build`)
  before testing a change to `examples/` or `console/` in compose.
- Don't touch the DarkSpark celld stack (compose project `darkspark`, ports 8787/3000).

## Traps already hit

- **zsh doesn't word-split `$VAR`.** `env $COMMON cmd` passes the whole string as one value, and `perl -pi … $files`
  sees one filename. Use `xargs` or write the variables out.
- **`unsafe_code` is forbidden in the workspace.** So no `std::env::set_var`: CLI flags reach the node through
  `Config::from_args`, not the environment. Clippy also denies `unwrap`/`expect`/`panic`, in `build.rs` too.
- **mlua-ir:**
  - variadics must be `mlua_ir::Variadic<T>`;
  - option structs need `#[serde(default, deny_unknown_fields)]` and fields with a Shape, which `serde_json::Value`
    lacks; that is why `sql.batch` takes `Unknown<…>` and parses it in Rust;
  - async host functions go through `lifecycle::async_function` (`create_async_function` is disallowed).
- **The app sandbox has no Luau `utf8` library.** Use `lib:unicode` (`grapheme_count`), which also gives the notes
  limits exact parity with JS `Intl.Segmenter`.
- **Luau `string.lower` is ASCII-only, and so is Postgres `lower()` under the C locale.** The embedded Postgres
  initialises with C. Case-insensitive matching uses `lower(x COLLATE pg_c_utf8)` (Postgres 17+).
- **A Lua table with a `nil` hole** (`{ nil, x }`) breaks positional SQL params. Use a sentinel (the notes app passes
  `-1` and `coalesce`s).
- **The embedded server's superuser is `postgres`** whatever `Settings.username` says.
- **nginx resolves upstreams once, at startup.** After a node container is recreated with a new IP, recreate
  `ingress` too, or `poc.ts` reports a node that "never serves".
- **Kafka offsets live in Postgres (`kafka_offsets`).** A fresh Redpanda with an old Postgres volume left the
  committed offsets past the end of the new log, and queues stopped silently. Fixed: `kafka.rs` `committed()` checks
  the offset against the broker's earliest and latest offsets and rewinds, overwriting the stored value, because
  commits only move it forward.
- **The playwright MCP browser may be held by another session.** For screenshots, run playwright-core directly from a
  small script (`chromium.launch()`, one page per colour scheme, `page.screenshot`). A copy of playwright-core is in
  `~/Projects/celld-test/node_modules/playwright-core`.

## Open before rc1

1. **Decide whether NeoCloud stays a crate in neoc or moves to its own repo.** It depends on `neoc-vm`,
   `neoc-vm-lib-json` and `mlua-ir` from this workspace.
2. **Initialise the embedded Postgres with a Unicode locale** (builtin provider `C.UTF-8`), so `lower()` is
   accent-aware for every app and not only where `COLLATE pg_c_utf8` is written out.
3. **Binary assets in bundles.** Files are text only today; `neocloud deploy` and `dev` skip anything that isn't
   UTF-8.
4. **`neocloud deploy --url <api>` prints `<api>/apps/<app>/`.** In the compose cluster that is the API port (3100);
   the apps are on 8788.
5. **The ~30 pedantic clippy warnings.** Casts, `map_or`, one long function in `cli.rs`.
6. **Native modules (cpath) for adapters, and more adapter-capable ports** (only telemetry today).
7. **Not yet built:** streaming responses and WebSockets, multi-tenant auth, an egress policy for apps' own
   `lib:http`, binding-level API docs (DarkSpark's console had an API tab), and wiring the notes agent API to MCP.
8. **Stale elsewhere:**
   - `crates/neocloud/docs/spike.md` (the original design study, moved here from the DarkSpark repo) still
     describes WASM adapters and the old name below its status note;
   - the old `darkspark-node` Docker image is still on disk;
   - the notes app cuts titles at 120 code points, not graphemes.

## Running it

`bun run up` in `crates/neocloud` starts the cluster (compose project `neocloud`). Then deploy the notes app with
`neocloud deploy examples/notes --url http://127.0.0.1:3100 --token dev-token`:

- apps: http://127.0.0.1:8788/apps/notes/
- console: http://127.0.0.1:3100/console/ (token `dev-token`)

Stop it with `bun run down`; add `-v` to drop its data.
