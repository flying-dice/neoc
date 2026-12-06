@AGENTS.md

## Requirements first

Start every task by identifying the affected requirements in the relevant product or app's `requirements/index.md`. Read the applicable stories, acceptance criteria, decisions, and design before proposing or editing behavior. When a task links a Jira issue, reconcile it with those requirements.

For new or changed behavior, update the requirements before implementation. Record the intended outcome and verifiable acceptance criteria, along with any decisions the task leaves to the implementer. Add or update the corresponding acceptance checks before changing code. A bug fix against an existing requirement can start with the regression check for that criterion.

Treat existing code as evidence of what ships today. Resolve material conflicts between instructions and requirements before coding. Keep the change scoped to the applicable criteria, run the checks that exercise them, and update the requirements' status from the results.

## Plan, build, review

Four shared skills carry the house rules, each a submodule in `.agents/skills` linked from `.claude/skills`: [fd-plan](.agents/skills/fd-plan/SKILL.md) for requirements vaults, user stories and acceptance criteria; [fd-build](.agents/skills/fd-build/SKILL.md) for building, starting with the `.feature` files written from those criteria, then the coding standard, testing and coverage, performance, UI and the clean-code review with its `TODO: clean-code` markers; and [fd-review](.agents/skills/fd-review/SKILL.md) for self-review before asking for review and for reviewing a pull request; and [fd-coordinate](.agents/skills/fd-coordinate/SKILL.md) is how the main thread delegates, staying a clean coordinator that hands planning, building and review to workers in fresh, isolated contexts and integrates their branches itself. Change a skill in its own repository, never inside the submodule, then bump the pin here.

## Public concept guides and journal

After reading the product requirements, consult [the public concept guides](_docs/README.md) for the current user guidance. Maintain `_docs/<concept>/neoc.md` for standalone neoc users and `_docs/<concept>/neocloud.md` for NeoCloud app authors and operators. Use lowercase, hyphenated concept folders.

When a finding changes what users should do or expect, add `_docs/<concept>/log/YYYY-MM-DD-<slug>.md`. Record the observation, the conditions under which it holds, its practical consequence and a link to the evidence. Choose findings worth revisiting, such as a surprising limit, a measured improvement or a change in permissions. Routine changes need no journal entry.

In the same change, revise each affected product guide to reflect the latest supported conclusion and link to the relevant journal entry. Keep earlier entries as dated evidence. When a later finding supersedes one, link the two and update the current guide. Keep examples runnable and use public, shareable evidence without credentials, private tickets or machine-specific paths. Add a new concept to the guide index so readers can find it.

For cross-runtime benchmarks and GitHub regression evidence, follow the [performance-baseline skill](.agents/skills/performance-baseline/SKILL.md). Keep the capability matrix current when adding a library or product feature.

# Handover: NeoCloud (`crates/neocloud`), state at 3 December 2026

`crates/neocloud` is **NeoCloud**: one binary that hot-deploys
Luau apps onto the neoc VM, from a laptop to a multi-node cluster. Positioning: between Lambda and Cloudflare Workers.
It began as a spike of "DarkSpark on neoc"; DarkSpark itself is a separate repo (`~/Projects/celld-test`,
`git@github.com:flying-dice/DarkSpark.git`) that runs JS Workers on celld.

It is merged into `develop` (built on the `feat/neocloud` branch, since deleted). The workspace root `Cargo.toml`
lists the crate and adds `[profile.release-neocloud]`. NeoCloud commits are made as
`fd-shockwave-bot <shockwave@flying-dice.com>`, only when the user asks.

`crates/neocloud/README.md` is the user-facing manual: the command line, the app format, the platform modules,
ports and adapters, and how the core works. Read it after the relevant requirements. This file holds what the README doesn't: the decisions,
how to verify a change, the traps found so far, and what remains before rc1.

## The decisions the user has made

- **Runtime:** the neoc Luau VM serves applications. NeoCloud’s platform modules use the `neocloud:` prefix.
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
  - `source` is a port: apps are installed into a **catalog** from **release archives** (GitHub Releases, GitLab
    Releases; S3 next). **The source (host, repository, token) belongs to the project**, entered with the app in the dashboard: no
    platform-wide connections, no node flags. An archive is
    the app's directory as a `.tar.gz` with `neocloud.json` (plus `name`, `version`, `description`) at its root; CI
    makes it with plain `tar`, NeoCloud stays out of the pipeline. Each app picks its asset by a name pattern (many
    apps per repository) and has an auto-deploy switch (off: pick the version). The **webhook only triggers the
    fetch**: a secret URL per app, nothing in a delivery is read or trusted, so no per-host signature schemes. Raw-source deploys from git were
    tried and dropped: apps with a build step need an artifact;
  - telemetry takes **Luau adapters only**. The adapter runtime is neoc plus cpath; native modules come later, and
    the WASM adapters were dropped.
- **Resource URIs:** apps import canonical `kv://`, `sql://`, `queue://` and `ipc://` addresses with `require`. A
  `resource_allowlist` admits literals and globs. The provider's active manifest must share the resource with the
  consumer, and each use rechecks that permission. The provider declares flat `exports` and returns the corresponding
  functions from its entry module. Stored revisions can still use their historical bindings. See the
  [manifest requirements](crates/neocloud/requirements/designs/001-manifest.md).
- **Zero trust by default:** an app VM gets no modules. `neocloud.json` declares `"apis"` (exactly what the code
  `require`s; unknown or duplicate entries are refused at deploy) and a person grants them per app (console
  Environment, `/api/apps/<app>/grants`, MCP `grant_module`). What gates a `require` is the grant alone: a granted
  module works even if undeclared, a declared one that isn't granted is pending and fails (whether an undeclared grant
  should work is an open question; the behaviour is unchanged). Catalog releases declaring more than the grants are held
  as `needs-approval` until accepted (accepting sets the grants to exactly what the release declares); same or fewer
  deploy as usual. Only the newest held release waits (older ones are `superseded`). A rollback to a revision that
  needs a since-revoked module is held the same way (`held: true`; accept grants and rolls back). Every grant change
  is recorded in `grant_history` with who made it (`console`, `cli`, `dev`, `mcp`, `install`), shown on the Environment
  page; a revision that fails to load leaves the live one serving. Direct deploys treat the manifest as a request (`grant` / `grant_declared`; CLI `--grant-declared`,
  `dev` auto-grants). Apps that predate it were migrated once by scanning their literal `require`s. The catalog of
  offered modules is `OFFERED` in `crates/domain/src/apis.rs`.
- **Rename and console:** the product was renamed to **neocloud**. The console is **Svelte 5 + shadcn-svelte (vega
  preset) + Vite + Tailwind 4**, with DarkSpark's logo, styling and UX copied on purpose.
- **Per-app SQL login roles:** each app's `neocloud:sql` runs on its own Postgres login role (password derived from a random
  platform secret kept sealed in the store), in its own schema, a member of no role and with no grant on the platform's tables, so `SET ROLE` and
  `SET SESSION AUTHORIZATION` reach nothing. The platform connects as itself only to create the role and schema.
- **One operations layer in the API:** `api/src/ops.rs` holds every control operation; REST handlers and MCP tools only
  map arguments and shape the answer. A new operation goes there first. `ApiError` is the one place that picks a status.
- **Secrets and the cluster key:** secrets and source tokens are sealed (ChaCha20-Poly1305) under the cluster key. A
  single node (embedded Postgres) makes its own key on its first start and keeps it in `<data-dir>/cluster.key`
  (owner-only); a node that joins its database must be given that key (the spec harness passes it). A cluster node given
  no key stores plain text and warns loudly at start.
- **Deleting an app** (`DELETE /api/apps/<app>[?force=true]`, `neocloud apps rm`, MCP `delete_app`, the console's Delete)
  removes everything the app owns, SQL role included. An exact authorized URI reference or historical required binding
  blocks deletion with 409 unless forced. `Store::delete_app` drops the SQL databases first, then the rows, then it is announced like a deploy.
- **Single node:** runs with **no external Postgres**: `postgresql_embedded` starts the real server as a child
  process. PGlite was rejected because it is WASM for JS, single-connection, and has no usable Rust bindings.

## Layout

```
crates/neocloud/                     the binary: wires the adapters into the services
  src/main.rs        process setup, serve(): store → adapters → Platform → workers → catalog → axum
  src/cli.rs         clap commands: serve (default), dev, init, deploy, apps, logs, secret, rollback
  src/config.rs      NodeArgs: every flag also reads NEOCLOUD_*; empty string = unset; default listen 127.0.0.1:8080; `Config { settings, api, source_poll, … }`
  src/embedded.rs    embedded Postgres (server binaries in ~/.neocloud/postgres-server or NEOCLOUD_POSTGRES_DIR)
  src/assets.rs      rust-embed: console/dist and examples/ (the `init` templates); implements the api's `Assets`
  build.rs           builds console/ with bun when its sources change (NEOCLOUD_SKIP_CONSOLE_BUILD=1 skips)
  crates/            library crates, dependencies pointing inward (see the README's "Code layout")
    domain/          neocloud-domain: bundle.rs (app format, validation), resource.rs (URIs, allowlists and provider permissions), cron.rs, sealed.rs,
                     token.rs (hex, tokens, digests), percent.rs
    ports/           neocloud-ports: KvPort, QueuePort, CachePort, SqlPort, SourcePort, Logs, AdapterRegistry, Coordination
    store/           neocloud-store: store.rs + schema.rs (advisory lock 4242, deploy/rollback/announce, secrets, nodes),
                     bindings.rs (resolve), catalog.rs, adapters.rs, coordination.rs; Postgres adapters kv.rs queue.rs
                     cache.rs sql.rs (per-app login roles) logs.rs
    adapter-valkey/  neocloud-adapter-valkey: cache on Valkey
    adapter-kafka/   neocloud-adapter-kafka: queue on Kafka (offsets in Postgres, `committed()` rewinds a stale offset)
    adapter-telemetry/  neocloud-adapter-telemetry: Luau telemetry sinks, LuauValidator
    sandbox/         neocloud-sandbox: vm.rs (engine, per-app module grants, deadline, memory cap, Vm, Platform),
                     modules/ (the neocloud:* modules, one file each; PLATFORM lists them)
    runtime/         neocloud-runtime: runtime.rs (pools, hot swap, previews, eviction), deploy.rs (deploy_bundle,
                     rollback_revision, DeployError), workers.rs, settings.rs (Settings: node, pools, budgets only)
    source/          neocloud-source: lib.rs (archive unpack, asset patterns, Providers), github.rs, gitlab.rs,
                     catalog/ (Catalog service: add, sync, build, view, poll; CatalogError; trigger for the webhook)
    api/             neocloud-api: router.rs, auth.rs, errors.rs (ApiError), ops.rs (each operation once), REST handlers
                     apps.rs data.rs catalog.rs adapters.rs cluster.rs, mcp.rs (25 tools over ops), serve.rs (apps, host
                     routing), console.rs (static files, safe_join), lib.rs (Assets, ApiSettings)
  console/           Svelte app: src/lib/components/{atoms,molecules,organisms,templates} (+ ui = shadcn), data/ (state,
                     client, mocks), pages/ as containers; 102 story files (332 stories), `bun run build-storybook`
  examples/          hello, notes (Framework7, from DarkSpark's ipad-notes), platform, collector, conformance
  adapters/webhook.luau
  scripts/           poc.ts, mvp.ts, conformance.ts (+ conformance.golden.json), bindings.ts, source.ts, deploy.ts (used by the scripts)
  compose.yaml       Postgres + node-a/b/c + nginx (ports 8788 apps, 3100 API/console), project `neocloud`
  compose.single.yaml  one container with its embedded Postgres (project `neocloud-single`)
  compose.valkey.yaml, compose.kafka.yaml   adapter overrides
  Dockerfile         bun console stage → cargo (release-neocloud profile) → debian-slim, CMD ["serve"]
  package.json       bun run dev | console | build | check | test | test:single | up | down
```

Dependencies point inward: domain ← ports ← adapters, store ← sandbox ← runtime ← source ← api, and only the binary
picks adapters. Iterate on the crate that holds the change (`cargo check -p neocloud-<name>`); rebuild the binary last.

## How to verify a change

Iterate on the crate alone (`cargo check -p neocloud`, `NEOCLOUD_SKIP_CONSOLE_BUILD=1` to skip the console build).
Before calling it done, run these from `crates/neocloud`:

| What | Command | Last result |
| --- | --- | --- |
| Rust | `cargo clippy -p <crate> --all-targets` and `cargo test -p <crate>` for `neocloud` and each of `neocloud-{domain,ports,store,adapter-valkey,adapter-kafka,adapter-telemetry,sandbox,runtime,source,api}` | 0 warnings in all 11; 47 unit tests pass (domain 19, sandbox 7, source 9, runtime 3, valkey 2, kafka 2, telemetry 1, api 1, neocloud 3); 5 store tests need Postgres and are ignored |
| Console | `bun run --cwd console check`, `bun run --cwd console build-storybook` | 0 errors, 0 warnings; 337 stories build; `check:testids` 0 elements without a `data-testid` |
| Cluster | `bun run up`, then `bun scripts/poc.ts --failover --cron`, `bun scripts/mvp.ts`, `bun scripts/conformance.ts` | all pass |
| Valkey | `docker compose -f compose.yaml -f compose.valkey.yaml up -d --wait`, `bun scripts/conformance.ts` | 44 commands conform |
| Kafka | `… -f compose.kafka.yaml up -d --wait`, `poc.ts --failover`, `mvp.ts` | all pass |
| Single | `bun run up:single`, `NEOCLOUD_SINGLE=1 bun scripts/mvp.ts` | all pass |
| Resource URIs | `bun run test:bindings` and `spec/neocloud/test_020_bindings.py` | See [Status](STATUS.md). |
| Grants | `bun run test:grants` (zero-trust module grants, starts its own node) | 54 checks pass |
| Catalog | `bun run test:source` (fake GitHub Enterprise and GitLab release hosts, starts its own node) | 63 checks pass |
| Native | `bun run test:native` (multi-file apps, zip/tar.gz/bundle deploys, operator native modules, starts its own node) | 26 checks pass |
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

0. **Waiting on the user** (options in `neocloud-decisions.md`, kept in the vault's Open Questions): a cron occurrence a
   dead node had claimed is not re-run (at-most-once, decision 029); a first revision that fails to load answers 502
   (no fallback to an older one); binary assets.

1. **Decide whether NeoCloud stays a crate in neoc or moves to its own repo.** It depends on `neoc-vm`,
   `neoc-vm-lib-json` and `mlua-ir` from this workspace.
2. **Initialise the embedded Postgres with a Unicode locale** (builtin provider `C.UTF-8`), so `lower()` is
   accent-aware for every app and not only where `COLLATE pg_c_utf8` is written out.
3. **Binary assets in bundles.** Files are text only today; `neocloud deploy` and `dev` skip anything that isn't
   UTF-8.
4. **Native modules (cpath) for adapters, and more adapter-capable ports** (only telemetry today).
5. **Not yet built:** streaming responses and WebSockets, multi-tenant auth, an egress policy for apps' own
   `lib:http`, binding-level API docs (DarkSpark's console had an API tab), and wiring the notes agent API to MCP.
6. **Stale elsewhere:**
   - the old `darkspark-node` Docker image is still on disk;
   - the notes app cuts titles at 120 code points, not graphemes.

## Running it

`bun run up` in `crates/neocloud` starts the cluster (compose project `neocloud`). Then deploy the notes app with
`neocloud deploy examples/notes --url http://127.0.0.1:3100 --token dev-token`:

- apps: http://127.0.0.1:8788/apps/notes/
- console: http://127.0.0.1:3100/console/ (token `dev-token`)

Stop it with `bun run down`; add `-v` to drop its data.
