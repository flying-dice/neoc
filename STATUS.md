# Status

State of the repository as of **3 December 2026**: what exists, how to check it, what's waiting on a decision, and what comes next.
Keep this file current when a piece of work lands; it's the first thing to read when picking the repo up again.

## What's here

| Product | Where | What it is |
| --- | --- | --- |
| **neoc** | `crates/neoc` (CLI), `crates/neoc-vm*`, `crates/neoc-vm-lib/*`, `crates/neoc-vm-vnd/*` | The Luau runtime: a rich module library backed by Rust crates, so scripts stay business logic. |
| **NeoCloud** | `crates/neocloud` (binary) and `crates/neocloud/crates/*` (ten library crates) | One binary that hot-deploys Luau apps from a laptop to a multi-node cluster, between Lambda and Cloudflare Workers. |
| **vos** | `apps/*`, `crates/vos-*`, `packages/*`, `client/` | The desktop and its apps (the original home of this repo). |

Shared pieces built for both neoc and NeoCloud: `neoc-package` (folder / zip / tar.gz / bundle reader), `neoc-native` and `neoc-abi` (native modules with a version check), `neoc-module` (the SDK line native modules add).

## Where things stand

### neoc
- **Zero trust like Deno:** a run loads only allowed modules. At a terminal neoc asks, naming the module and the call site: no / allow once / allow always (written to `neoc.json`). In CI or with `--no-prompt` it refuses with the fix. `--allow`, `-A`. A package's own `neoc.json` is a request you confirm once (trust store, keyed by an archive's content).
- **Modules follow Lua 5.1 §5.3 exactly:** `package.loaded`, `preload`, `path`, `cpath`, all-in-one; `LUA_PATH` / `LUA_CPATH` with `;;`. Built-ins are `package.preload` entries.
- **Native modules:** plain mlua `#[mlua::lua_module]` plus `neoc_module::abi!();`, found on `package.cpath`, version-checked by reading the file before it's loaded.
- **Projects:** `neoc init` (app, Luau library, Rust library, app + Rust) writes files only; neoc never runs cargo. `neoc bundle`, `neoc run <dir|zip|tar.gz>`, `neoc compile` (one executable with prebuilt native libraries).
- Requirements: [`crates/neoc/requirements/`](crates/neoc/requirements/index.md). Manual: [`crates/neoc/README.md`](crates/neoc/README.md).

### NeoCloud
- **Crates:** domain, ports, store, adapter-valkey/kafka/telemetry, sandbox, runtime, source, api; dependencies point inward, raw SQL only in the store.
- **Catalog:** apps installed from GitHub/GitLab release archives, source per project, webhook only triggers a fetch, auto-deploy, previews.
- **Zero trust:** apps declare modules in `apis`; grants decide; releases or rollbacks that need more are held until accepted (newest held wins); every grant change is logged with who made it (console, cli, dev, mcp).
- **Security:** each app's SQL runs as its own login role; a single node without a cluster key generates one, so secrets and tokens are always encrypted.
- **Packaging:** deploy or release a folder, zip, tar.gz or bundle; apps `require` their neighbours; native modules come from the node's `LUA_CPATH`, granted per app, never inside app packages.
- **Resource URIs:** `require` resolves KV, SQL, queues and flat IPC exports through the consumer’s `resource_allowlist` and the provider’s active sharing policy. Globs cover later providers. Each operation rechecks access.
- **Apps can be deleted** from the API, CLI, MCP and console. Exact authorized references to shared resources and historical required bindings block deletion unless forced.
- **Console:** Svelte 5 + shadcn-svelte, atomic design, data layer separate from components, Storybook for everything (337 stories), stable `data-testid` on every interactive element (`bun run check:testids`).
- **Docker:** published images `ghcr.io/flying-dice/neoc` and `ghcr.io/flying-dice/neocloud` (`.github/workflows/images.yml`), and a fleet in `crates/neocloud/compose.yaml` (Postgres + scalable nodes + an nginx ingress that re-resolves nodes).
- **MCP:** 35 tools at `/mcp`.
- Requirements: [`crates/neocloud/requirements/`](crates/neocloud/requirements/index.md). Manual: [`crates/neocloud/README.md`](crates/neocloud/README.md). Handover: the NeoCloud section of [`CLAUDE.md`](CLAUDE.md).

### Executable spec
[`spec/`](spec/README.md): a pytest suite that drives neoc and NeoCloud as black boxes, every test tagged with the story and acceptance criterion it encodes (`pytest --spec-report` prints the coverage table). Criteria the vaults mark "not met" are strict xfails, so they fail the day the code catches up. Runs against local builds (`--target local`) or the Docker images and throwaway Compose stacks (`--target docker`); CI runs it against freshly built images (`.github/workflows/spec.yml`).

### Examples
[`examples/`](examples/README.md): one of each project kind (`greeter-app`, `text_utils`, `fast_hash`, `hash-tool`) and `neocloud-demo` (a Luau library bundled in and a native module from the node's `LUA_CPATH`), each with "In neoc" and "In NeoCloud" instructions; `bun examples/check.ts` runs the chain.

### Apps already on NeoCloud
The local demo node follows the public GitHub releases for [Apps v1.11.1](https://github.com/flying-dice/neocloud-apps/releases/tag/v1.11.1), [Notes v1.6.1](https://github.com/flying-dice/neocloud-notes/releases/tag/v1.6.1), and [Calculator v1.1.1](https://github.com/flying-dice/neocloud-calculator/releases/tag/v1.1.1). GitHub Actions publishes the archives, and the node checks GitHub every five minutes without an account token. The [default app catalog](crates/neocloud/README.md#default-app-catalog) lists the settings for installing them on another node.

## Checks (last run)

| Check | Result |
| --- | --- |
| Clippy, the 18 neoc and NeoCloud crates (workspace lints, pedantic) | 0 warnings |
| Their unit and integration tests | 289 pass |
| `spec/neoc` (local / docker) | 353 pass, 1 xfail / 348 pass, 1 xfail |
| `spec/neocloud` API + GUI (local) | 413 pass, 15 skipped, 0 fail, 0 xfail |
| NeoCloud resource URI acceptance (story 020) | 12 pass, all 9 criteria covered. The resource smoke script passes 26 checks. |
| NeoCloud scripts: source / grants / native | 63 / 54 / 26 |
| Console: type check, Storybook render, test ids | 0 errors, 337 stories, 0 missing |
| Requirements link checks | neoc 57 pages, NeoCloud 86 pages |

How to run each is in [`spec/README.md`](spec/README.md), the NeoCloud verify table in `CLAUDE.md`, and [`AGENTS.md`](AGENTS.md) (run only the checks that cover a change).

## Waiting on a decision

Each is a **Decision** issue in Jira (project NEOC), assigned to the product owner, with the question, context and options; the vaults' Open Questions hold the same detail. Record the outcome in the issue, then the vault and the spec follow it.

**neoc**
1. [NEOC-560](https://flying-dice.atlassian.net/browse/NEOC-560): what Ctrl-C does to a script that ignores the shutdown signal (the one remaining xfail): keep, exit on a second Ctrl-C, or a grace period.
2. [NEOC-561](https://flying-dice.atlassian.net/browse/NEOC-561): whether `*.test.luau` files are summarised and fail the run like `*.test.lua`.
3. [NEOC-562](https://flying-dice.atlassian.net/browse/NEOC-562): whether `neoc run <dir>` skips a Rust `target/` folder.
4. [NEOC-563](https://flying-dice.atlassian.net/browse/NEOC-563): whether `neoc compile` accepts `--allow` (and how `lib:compile` should match it).

**NeoCloud**
5. [NEOC-564](https://flying-dice.atlassian.net/browse/NEOC-564): cron: keep at-most-once (a run claimed by a node that dies is lost), or at-least-once with leases.
6. [NEOC-565](https://flying-dice.atlassian.net/browse/NEOC-565): a node that has never loaded an app answering 502 on a bad first revision: keep, or fall back to an older revision.
7. [NEOC-566](https://flying-dice.atlassian.net/browse/NEOC-566): binary assets in bundles (images, fonts): keep text only, or store them.
8. [NEOC-567](https://flying-dice.atlassian.net/browse/NEOC-567): whether NeoCloud stays a crate in this repo or moves to its own.

## Known limits
- Native module loading is proven on macOS; Linux is exercised in the Docker images; **Windows can't load native modules** (mlua has no Luau module mode there).
- NeoCloud across several real nodes with native modules (a node missing a module) is specified and unit-tested, not exercised end to end.
- Identity (`neocloud:identity`, multi-user auth) is **shelved**; the console and API use one token.
- Images publish to the GitHub Container Registry (`ghcr.io/flying-dice/…`, the default) with the workflow's own token, and to Docker Hub (`flyingdice/…`, a mirror for GUIs that only source from Docker Hub) with the `DOCKERHUB_USERNAME` / `DOCKERHUB_TOKEN` secrets.
- The tokens pasted during setup (GitLab project and group tokens) should be rotated.

## Next

1. Answer the eight Decision issues above (NEOC-560 to NEOC-567); the vaults and the spec turn each answer into criteria and tests. New decisions go into Jira the same way.
2. Publish the first versioned images with a `v0.x` tag (a push to `develop` publishes `edge`).
3. Linux end-to-end for native modules outside Docker; a multi-node native-module run.
4. **Long term: move the vos apps onto NeoCloud**, as was done for Notes and Calculator (see below).

## Long term: vos apps as NeoCloud apps

The pattern is proven by Notes and Calculator: a Framework7 page over a Luau backend, released as an archive from its own repository, installed from the catalog, registered on the desktop, declaring exactly the modules it uses. The house style and the steps are in the `neocloud-apps` skill (`~/.claude/skills/neocloud-apps`), and every vos app already has a requirements vault in `apps/<app>/requirements/`.

The apps split by what they need from the platform:

| Kind | Apps | What moving them takes |
| --- | --- | --- |
| **Data apps** | notes ✓, calculator ✓, todos, notebooks, projects, pages, skills, agents | KV, SQL, HTTP and the platform modules NeoCloud already grants. Port one at a time like Notes. |
| **Host apps** | containers, processes, terminal, dns, services, keychain, telemetry | They reach the machine (Docker, processes and ptys, DNS, systemd, the keychain, telemetry). NeoCloud's sandbox forbids that by design, so each needs an operator-installed native module granted per app (and a decision whether it belongs on a shared platform at all, or only on a single home-lab node). |

Suggested order: todos → notebooks → projects → pages → skills → agents, then decide the host apps one by one, starting with the one whose native module is simplest to make safe.
