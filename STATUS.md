# Status

State of the repository as of **6 December 2026**: what exists, how to check it, what's waiting on a decision, and what comes next.
Keep this file current when a piece of work lands; it's the first thing to read when picking the repo up again.

## What's here

| Product | Where | What it is |
| --- | --- | --- |
| **neoc** | `crates/neoc` (CLI), `crates/neoc-vm*`, `crates/neoc-vm-lib/*` | The Luau runtime: a rich module library backed by Rust crates, so scripts stay business logic. |
| **NeoCloud** | `crates/neocloud` (binary) and `crates/neocloud/crates/*` (ten library crates) | A platform for Luau apps, between Lambda and Workers: one binary that hot-deploys them from a laptop to a multi-node cluster. |

Native modules (Rust crates a script loads through a `.luaurc` alias) are not built here: each lives in its own repository on `crates/neoc-module`, `crates/neoc-module-spec` and the module kit (`tooling/module-kit`, image `ghcr.io/flying-dice/neoc-module-kit`), and is distributed separately. The sixteen `vnd:` modules neoc used to link left this way on 6 December 2026 ([design 007](crates/neoc/requirements/designs/007-vendored-native-plugins.md)). The desktop host and its apps left the repository the same day; the apps live in their own repositories.

Shared pieces built for both neoc and NeoCloud: `neoc-package` (folder / zip / tar.gz / bundle reader), `neoc-native` and `neoc-abi` (native modules with a version check), `neoc-module` (the SDK line native modules add).

## Where things stand

### neoc
- **Zero trust like Deno:** a run loads only allowed modules. At a terminal neoc asks, naming the module and the call site: no / allow once / allow always (written to `neoc.json`). In CI or with `--no-prompt` it refuses with the fix. `--allow`, `-A`. A package's own `neoc.json` is a request you confirm once (trust store, keyed by an archive's content).
- **Modules follow Lua 5.1 §5.3 for Luau files:** `package.loaded`, `preload`, `path`; `LUA_PATH` with `;;`. Native libraries are reached only through an alias or a path (no `package.cpath` since NEOC-728). Built-ins are `package.preload` entries.
- **Native modules:** an mlua-ir module plus `neoc_module::module!`, with mlua from `neoc-module` (what `neoc init --kind rust-lib` writes and every module repository uses; a plain mlua module adds `neoc_module::abi!();`), required through an alias, version-checked by reading the file before it's loaded.
- **Projects:** `neoc init` (app, Luau library, Rust library, app + Rust) writes files only; neoc never runs cargo. `neoc bundle`, `neoc run <dir|zip|tar.gz>`, `neoc compile` (one executable with prebuilt native libraries).
- Requirements: [`crates/neoc/requirements/`](crates/neoc/requirements/index.md). Manual: [`crates/neoc/README.md`](crates/neoc/README.md).

### NeoCloud
- **Crates:** domain, ports, store, adapter-valkey/kafka/telemetry, sandbox, runtime, source, api; dependencies point inward, raw SQL only in the store.
- **Catalog:** apps installed from GitHub/GitLab release archives, source per project, webhook only triggers a fetch, auto-deploy, previews.
- **Zero trust:** apps declare modules in `apis`; grants decide; releases or rollbacks that need more are held until accepted (newest held wins); every grant change is logged with who made it (console, cli, dev, mcp).
- **Security:** each app's SQL runs as its own login role; a single node without a cluster key generates one, so secrets and tokens are always encrypted.
- **Packaging:** deploy or release a folder, zip, tar.gz or bundle; apps `require` their neighbours; no native module loads (a node no longer reads `LUA_CPATH`, NEOC-728; native modules come back inside an app's `.app.ntar`, NEOC-768), and a library inside an app package is refused.
- **Resource URIs:** `require` resolves KV, SQL, queues and flat IPC exports through the consumer’s `resource_allowlist` and the provider’s active sharing policy. Globs cover later providers. Each operation rechecks access.
- **Apps can be deleted** from the API, CLI, MCP and console. Exact authorized references to shared resources and historical required bindings block deletion unless forced.
- **Console:** Svelte 5 + shadcn-svelte, atomic design, data layer separate from components, Storybook for everything (337 stories), stable `data-testid` on every interactive element (`bun run check:testids`).
- **Docker:** published images `ghcr.io/flying-dice/neoc` and `ghcr.io/flying-dice/neocloud` (`.github/workflows/images.yml`), and a fleet in `crates/neocloud/compose.yaml` (Postgres + scalable nodes + an nginx ingress that re-resolves nodes).
- **MCP:** 35 tools at `/mcp`.
- Requirements: [`crates/neocloud/requirements/`](crates/neocloud/requirements/index.md). Manual: [`crates/neocloud/README.md`](crates/neocloud/README.md). Handover: [`crates/neocloud/CLAUDE.md`](crates/neocloud/CLAUDE.md).

### Executable spec
[`spec/`](spec/README.md): a pytest suite that drives neoc and NeoCloud as black boxes, every test tagged with the story and acceptance criterion it encodes (`pytest --spec-report` prints the coverage table). Criteria the vaults mark "not met" are strict xfails, so they fail the day the code catches up. Runs against local builds (`--target local`) or the Docker images and throwaway Compose stacks (`--target docker`); CI runs it against freshly built images (`.github/workflows/spec.yml`).

### Examples
[`examples/`](examples/README.md): one of each project kind (`greeter-app`, `text_utils`, `fast_hash`, `hash-tool`) and `neocloud-demo` (a Luau library bundled in), each with "In neoc" and "In NeoCloud" instructions; [`spec/neoc/test_examples.py`](spec/neoc/test_examples.py) builds and runs them.

### Apps already on NeoCloud

## Release

**[v0.3.0](https://github.com/flying-dice/neoc/releases/tag/v0.3.0)**, released 7 December 2026 from commit `339b1a2b`: neoc as a drop-in replacement for Lute v1.0.0.

- **Assets:** `neoc` for Linux x86-64 and arm64, macOS arm64 and x86-64, and Windows x86-64; `neocloud` for Linux and macOS; `SHA256SUMS` and `neoc-module-abi.txt`.
- **Next release:** drops Intel Macs (`x86_64-apple-darwin`): macOS is arm64 only ([decision 039](crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)).
- **Install:** `curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash -s -- neoc neocloud` (both; the default is `neoc` alone, `neocloud` alone installs NeoCloud only). Piped from Windows CMD into `bash.exe`/`wsl.exe` it refuses; see the README's Install section.
- **Images:** `ghcr.io/flying-dice/{neoc,neocloud,neoc-module-kit}:0.3.0`, mirrored at `flyingdice/…` on Docker Hub.
- **ABI:** `neoc-module/1 luau/740 mlua/0.12.2`.
- **Verified:** the macOS arm64 binary matches `SHA256SUMS` and reports 0.3.0 at `339b1a2b`; the amd64 `neoc` image runs a script that loads `@neoc/time`; the `neocloud` and `neoc-module-kit` images report 0.3.0; the Docker Hub mirror resolves.
- **Known:** `@neoc/task` spawn-and-await costs 57% more than its earlier reference; performance work follows this release ([journal](_docs/performance/log/2026-12-07-task-spawn-await-regression.md)).

The previous release, [v0.2.0](https://github.com/flying-dice/neoc/releases/tag/v0.2.0), was released on 6 December 2026 from commit `9d631038`.

## Checks (last run)

| Check | Result |
| --- | --- |
| Clippy, all 55 workspace crates (each inherits the workspace lints, pedantic) | 0 warnings |
| Their unit and integration tests | 289 pass |
| `spec/neoc` (local / docker) | 353 pass, 1 xfail / 348 pass, 1 xfail |
| `spec/neocloud` API + GUI (local) | 413 pass, 15 skipped, 0 fail, 0 xfail |
| NeoCloud resource URI acceptance (story 020) | 12 pass, all 9 criteria covered. The resource smoke script passes 26 checks. |
| NeoCloud scripts: source / grants / native | 63 / 54 / 26 |
| Console: type check, Storybook render, test ids | 0 errors, 337 stories, 0 missing |
| Requirements link checks | neoc 57 pages, NeoCloud 86 pages |

How to run each is in [`spec/README.md`](spec/README.md), the NeoCloud verify table in [`crates/neocloud/CLAUDE.md`](crates/neocloud/CLAUDE.md), and [`AGENTS.md`](AGENTS.md) (run only the checks that cover a change).

## Waiting on a decision

Each is a **Decision** issue in Jira (project NEOC), assigned to the product owner, with the question, context and options; the vaults' Open Questions hold the same detail. Record the outcome in the issue, then the vault and the spec follow it.

**neoc**
1. [NEOC-560](https://flying-dice.atlassian.net/browse/NEOC-560): what Ctrl-C does to a script that ignores the shutdown signal (the one remaining xfail): keep, exit on a second Ctrl-C, or a grace period.
2. [NEOC-561](https://flying-dice.atlassian.net/browse/NEOC-561): whether `*.test.luau` files are summarised and fail the run like `*.test.lua`.
3. [NEOC-562](https://flying-dice.atlassian.net/browse/NEOC-562): whether `neoc run <dir>` skips a Rust `target/` folder.
4. [NEOC-563](https://flying-dice.atlassian.net/browse/NEOC-563): whether `neoc compile` accepts `--allow` (and how `@neoc/compile` should match it).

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
2. Convert each `flying-dice/neoc-vnd-<name>` repository into a native module on the module kit and release it on its own.
3. Linux end-to-end for native modules outside Docker; a multi-node native-module run.
4. NeoCloud's apps live in their own repositories ([neocloud-apps](https://github.com/flying-dice/neocloud-apps), [neocloud-notes](https://github.com/flying-dice/neocloud-notes) and the rest), released as archives and installed from the catalog; nothing of them is built here.
