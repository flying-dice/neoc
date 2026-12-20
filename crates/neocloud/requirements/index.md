---
type: requirements-index
status: "DRAFT"
---

# NeoCloud product requirements

NeoCloud is a platform for Luau apps, between Lambda and Workers: one binary that hot-deploys them onto the neoc VM, from a laptop to a multi-node cluster. A single node runs with no external Postgres.

It is described here as the **intended product**, first written from the README, the handover decisions and the user's decisions of 2026-12-02, then checked against the code (the user allowed reading it for this build-out). Each story ends with a *Status today* line saying what the code meets. Before the first release there are no backward-compatibility or migration obligations ([Owe no migration](decisions/035-owe-no-migration-before-the-first-release.md)). Where it reuses neoc behaviour (module loading, packaging, the VM), the neoc requirements are the source: [neoc requirements](../../neoc/requirements/index.md).

## Objective

Let a person put a Luau app live in moments, on one laptop or a cluster, with state, background work, releases and security built in, and without running services of their own.

**Users**

- **Operators and home-labbers** run nodes, install apps from releases and decide what each app may use.
- **App developers** write, deploy, preview and roll back apps.
- **Platform engineers** run clusters and swap the cache, queue and telemetry adapters.
- **Agents** do all of the above through MCP.

## Stories

- [Run one node with no external services](stories/001-run-one-node-with-no-external-services.md) (Must have)
- [Run a cluster of identical nodes](stories/002-run-a-cluster-of-identical-nodes.md) (Must have)
- [Deploy an app from a folder](stories/003-deploy-an-app-from-a-folder.md) (Must have)
- [Deploy as a zip, a tarball or a single file](stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md) (Must have)
- [Deploy live on every node at once](stories/005-deploy-live-on-every-node-at-once.md) (Must have)
- [Preview a revision before it is live](stories/006-preview-a-revision-before-it-is-live.md) (Should have)
- [Roll back to an earlier revision](stories/007-roll-back-to-an-earlier-revision.md) (Must have)
- [Develop with a local node that redeploys on save](stories/008-develop-with-a-local-node-that-redeploys-on-save.md) (Should have)
- [Start an app from a template](stories/009-start-an-app-from-a-template.md) (Should have)
- [Split an app across files](stories/010-split-an-app-across-files.md) (Must have)
- [Start with no modules and grant what an app needs](stories/011-start-with-no-modules-and-grant-what-an-app-needs.md) (Must have)
- [Review and change an app's modules on the Environment page](stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md) (Must have)
- [Decide on modules when I deploy directly](stories/013-decide-on-modules-when-i-deploy-directly.md) (Must have)
- [Install native modules on a node](stories/014-install-native-modules-on-a-node.md) (Should have)
- [Add an app from releases](stories/015-add-an-app-from-releases.md) (Must have)
- [Keep an app in step with its releases](stories/016-keep-an-app-in-step-with-its-releases.md) (Must have)
- [Choose automatic deploys or pick the version](stories/017-choose-automatic-deploys-or-pick-the-version.md) (Must have)
- [Hold a release that asks for more modules](stories/018-hold-a-release-that-asks-for-more-modules.md) (Must have)
- [Change an app's source](stories/019-change-an-app-s-source.md) (Should have)
- [Share resources and import them by URI](stories/020-share-a-resource-and-bind-to-another-app-s.md) (Must have)
- [Store values by key](stories/021-store-values-by-key.md) (Must have)
- [Use my own SQL database](stories/022-use-my-own-sql-database.md) (Must have)
- [Run background work from a queue](stories/023-run-background-work-from-a-queue.md) (Must have)
- [Run work on a schedule](stories/024-run-work-on-a-schedule.md) (Must have)
- [Set variables and secrets](stories/025-set-variables-and-secrets.md) (Must have)
- [Use a fast cache and swap its backend](stories/026-use-a-fast-cache-and-swap-its-backend.md) (Should have)
- [Move queues onto Kafka](stories/027-move-queues-onto-kafka.md) (Could have)
- [See an app's logs and send them elsewhere](stories/028-see-an-app-s-logs-and-send-them-elsewhere.md) (Should have)
- [See the cluster](stories/029-see-the-cluster.md) (Must have)
- [Operate NeoCloud as an agent](stories/030-operate-neocloud-as-an-agent.md) (Must have)
- [Browse and add projects in the console](stories/031-browse-and-add-projects-in-the-console.md) (Must have)
- [Manage one app in the console](stories/032-manage-one-app-in-the-console.md) (Should have)
- [Keep an app within limits](stories/033-keep-an-app-within-limits.md) (Must have)
- [Reach an app by path or by its own host name](stories/035-reach-an-app-by-path-or-by-its-own-host-name.md) (Must have)
- [Install a telemetry adapter](stories/036-install-a-telemetry-adapter.md) (Should have)
- [Check that a node is healthy](stories/037-check-that-a-node-is-healthy.md) (Must have)
- [Delete an app](stories/038-delete-an-app.md) (Must have)
- [Author and serve a service with the app-safe Lute surface](stories/039-author-and-serve-a-service-with-the-app-safe-lute-surface.md) (Must have)
- [Deploy a sealed app](stories/040-deploy-a-sealed-app.md) (Must have)
- [Run the same apps in separate namespaces](stories/045-run-the-same-apps-in-separate-namespaces.md) (Must have)
- [Delete a key from an app's key-value store](stories/046-delete-a-key-from-an-app-s-key-value-store.md) (Must have)

- [Install by name](stories/041-install-by-name.md)
- [Develop and publish an app](stories/043-develop-and-publish-an-app.md)
- [Contribute a built-in module](../../neoc/requirements/stories/044-contribute-a-built-in-module.md)
- [Built-in module contribution template](../contributor-template/README.md)

## Designs

- [The app manifest (neocloud.json)](designs/001-manifest.md)
- [Control API and MCP operations](designs/002-control-api-and-mcp.md)
- [Console: Projects](designs/003-console-projects.md)
- [Console: Releases and a held release](designs/004-console-releases.md)
- [Console: Environment modules](designs/005-console-environment-modules.md)
- [Console: Cluster](designs/006-console-cluster.md)
- [Console: an app's pages](designs/007-console-app-pages.md)
- [Console: Adapters](designs/008-console-adapters.md)
- [Command line and node settings](designs/009-command-line-and-node-settings.md)
- [Compare one NeoCloud node with one OpenResty worker](designs/010-four-app-openresty-benchmark.md)
- [Measure interference between apps](designs/011-app-neighbour-benchmark.md)

## Decisions

- [Run apps on the neoc Luau VM](decisions/001-run-apps-on-the-neoc-luau-vm.md)
- [Pass payloads by reference](decisions/002-pass-payloads-by-reference.md)
- [Keep the scope small: KV instead of Durable Objects](decisions/003-keep-the-scope-small.md)
- [Use Postgres for everything in the default build](decisions/004-use-postgres-for-everything.md)
- [Ports with swappable adapters, chosen by configuration](decisions/005-ports-and-adapters-configured-like-spring.md)
- [Telemetry takes Luau adapters only](decisions/006-telemetry-takes-luau-adapters-only.md)
- [Keep the source with the project](decisions/007-keep-the-source-with-the-project.md)
- [Let the webhook only trigger a fetch](decisions/008-let-the-webhook-only-trigger-a-fetch.md)
- [Install apps from release archives and stay out of CI](decisions/009-install-from-release-archives.md)
- [Let owners opt in to sharing](decisions/010-let-owners-opt-in-to-sharing.md)
- [Deny every module by default (zero trust)](decisions/011-deny-every-module-by-default.md)
- [Hold releases that ask for more modules](decisions/012-hold-releases-that-ask-for-more.md)
- [Load modules the way Lua 5.1 does](decisions/013-load-modules-as-lua-51-does.md)
- [Install native modules by the operator only](decisions/014-install-native-modules-by-operator-only.md) (superseded by 040)
- [Let direct deploys propose and people decide](decisions/015-let-direct-deploys-propose-and-people-decide.md)
- [Accept a folder, a zip, a tarball or one bundle file](decisions/016-accept-four-package-forms.md)
- [Run each app's SQL as its own database login](decisions/017-run-each-apps-sql-as-its-own-login.md)
- [Shelve identity (`neocloud:identity`)](decisions/018-shelve-identity.md)
- [Embed Postgres for a single node](decisions/019-embed-postgres-for-one-node.md)
- [Build the console in Svelte with DarkSpark's look](decisions/020-build-the-console-in-svelte.md)
- [Share one implementation with neoc](decisions/021-share-one-implementation-with-neoc.md)
- [Serve controller APIs under `/api`, webhooks under `/api/webhooks`, MCP at `/mcp`](decisions/022-serve-the-control-surface-under-api-and-mcp.md)
- [Ship one binary from laptop to cluster](decisions/023-support-local-and-cluster-with-one-binary.md)
- [Run every duty on every node](decisions/024-run-every-duty-on-every-node.md)
- [Swap an app when a change is announced, and let running requests finish](decisions/025-swap-an-app-on-announcement-and-let-requests-finish.md)
- [Keep every revision, named by its content](decisions/026-keep-every-revision-named-by-its-content.md)
- [Retry queue messages with backoff and keep dead letters](decisions/027-retry-queue-messages-with-backoff-and-keep-dead-letters.md)
- [Set fixed default limits for a call, memory and size](decisions/028-set-fixed-default-limits.md)
- [Schedule in UTC to the minute, once](decisions/029-schedule-in-utc-to-the-minute-once.md)
- [Grant a template's modules when it is created](decisions/030-grant-a-templates-modules-when-it-is-created.md)
- [Deliver logs best-effort and keep them for a week](decisions/031-deliver-logs-best-effort-and-keep-them-for-a-week.md)
- [Keep the cache lossy and its commands identical](decisions/032-keep-the-cache-lossy-and-its-commands-identical.md)
- [Record who granted each module](decisions/033-record-who-granted-each-module.md)
- [Hand platform values to apps without a grant](decisions/034-hand-platform-values-to-apps-without-a-grant.md)
- [Owe no migration before the first release](decisions/035-owe-no-migration-before-the-first-release.md)
- [Hold only the newest release, and hold a rollback that needs a revoked module](decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)
- [Let MCP change grants, and log who did](decisions/037-let-mcp-change-grants-and-log-who-did.md)
- [Delete an app and everything it owns](decisions/038-delete-an-app-and-everything-it-owns.md)
- [Grade performance against the pinned OpenResty reference, where a criterion asks](decisions/039-grade-performance-against-the-openresty-reference.md)
- [Native modules travel only in an app's `.app.ntar`](decisions/040-native-modules-travel-only-in-an-apps-ntar.md) (supersedes 014)
- [Name the platform modules `@neocloud/*` and offer only Lute's digests](decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)
- [Admit a sealed app before it runs, and grant its library by the file's name](decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)
- [Put apps in namespaces by a qualified name](decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)

## Non-functional requirements

- **Zero trust by default.** An app with no grants runs pure Luau and can `require` nothing; every module, including HTTP and JSON, is declared and granted per module (values the platform hands the app need no grant). A native library runs only from the app's own `.app.ntar`, admitted before any code runs and loaded only when the operator grants its name ([decision 042](decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)). Status: met, except that a granted module is usable even when the app does not declare it.
- **Multi-node consistency.** A deploy, rollback, grant revocation or share change takes effect on every node within 1 second of it being made (typically milliseconds; up to the 5 s refresh if an announcement is missed), with no session affinity. A cron occurrence and a queue message are each handled by one node at a time.
- **Single binary.** The node, console, templates, CLI and MCP server are one `neocloud` executable.
- **No external services for one node.** A single node starts and persists state with nothing installed besides the binary (the first run downloads the database server unless the offline build is used).
- **Adapters are swappable.** The cache moves to Valkey, queues to Kafka and telemetry to Luau adapters by configuration alone, with the same behaviour checked by a conformance suite (cache). Switching does not migrate data.
- **Secrets encrypted at rest.** Secret values and source tokens are stored encrypted under the cluster key and are never shown again; a single node makes its own key on its first start and keeps it beside its data; a cluster node given no key stores plain text and warns loudly at start.
- **Isolation between apps.** An app's SQL, KV and queues are private unless the owner shares them; an app's database login cannot reach platform data.
- **Actionable errors.** A refusal or failure says what happened and what to do next, naming the app, module or node.
- **Bounded apps.** Time, memory and size have limits that fail clearly; the defaults are in [Command line and node settings](designs/009-command-line-and-node-settings.md) (10 s a call, 64 MiB a VM, 2 VMs per app per node, 120 s idle, 8 MiB of app files, 8 MiB a request).
- **Accountable changes.** Every grant, revoke and acceptance is logged with who or what made it and visible per app in the console ([Let MCP change grants, and log who did](decisions/037-let-mcp-change-grants-and-log-who-did.md)). Status: met (`grant_history`, the Environment page).
- **Logs are bounded and never slow a request.** Kept 7 days, written in batches off the request path.

## Assumptions

- Postgres is the only required shared dependency; a cluster is nodes pointed at one database behind any load balancer.
- A person who can reach the control API with the token is an operator.
- CI makes release archives; NeoCloud never builds apps.

## Out of Scope

- **Identity (`neocloud:identity`)**, with Postgres by default and Luau adapters: shelved ([Shelve identity](decisions/018-shelve-identity.md)). Not a story.
- Durable Objects, workflows and WebSocket rooms ([Keep the scope small](decisions/003-keep-the-scope-small.md)).
- Streaming responses and WebSockets (not yet built, not decided).
- WASM adapters (dropped).
- Raw-source deploys from git.
- Platform-wide source connections.
- Shipping native code inside an app's folder, zip, tarball or bundle (it will travel in an `.app.ntar`, NEOC-768).
- Disabling parts of the neoc API beyond the allowlist: needed eventually, not now.
- A migration for apps deployed before grants ([Owe no migration](decisions/035-owe-no-migration-before-the-first-release.md)).

## Open questions

Each item quotes the statements that conflict or leave a gap. The user answered the questions about payloads, the migration, held releases and MCP on 2026-12-02; they are now decisions ([Hand platform values to apps without a grant](decisions/034-hand-platform-values-to-apps-without-a-grant.md), [Owe no migration](decisions/035-owe-no-migration-before-the-first-release.md), [Hold only the newest release](decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md), [Let MCP change grants, and log who did](decisions/037-let-mcp-change-grants-and-log-who-did.md)) and the stories say what the code still lacks. Questions about package self-grants, old or `-A` executables, native trust by name and Rust needing cargo belong to the [neoc requirements](../../neoc/requirements/index.md).

### Contradictions between decisions, README and code

1. **Declared and granted vs granted.** The README formerly said "The effective set is declared and granted"; it now says the grant alone decides. The story and decision say a module needs both. The code lets a granted module be used whether or not `apis` lists it (a deploy with `grant: [...]` and no `apis` serves; `apis` only shows what is pending). Should declaring be required to use a granted module? See [Start with no modules and grant what an app needs](stories/011-start-with-no-modules-and-grant-what-an-app-needs.md).
2. **Accepting a release replaces the grants.** The README now says so (it formerly said "accepting grants the new modules"). The code makes the grants exactly the modules the release declares, so a module the app had and the release no longer declares is revoked. Is that wanted? See [Hold a release that asks for more modules](stories/018-hold-a-release-that-asks-for-more-modules.md).
3. **A deploy that fails to load.** Resolved: the deploy is accepted without being loaded, and a node that fails to build the new revision keeps serving the old one and says so in the app's log. A node that has never loaded the app has nothing to keep serving and answers 502 (checked by `test_005_hot_deploy.py`); whether it should fall back to the last revision that loaded is a question for the user: it would make a first-load failure invisible to callers. See [Deploy live on every node at once](stories/005-deploy-live-on-every-node-at-once.md). Decision in Jira: [NEOC-565](https://flying-dice.atlassian.net/browse/NEOC-565).
4. **Template creation grants modules.** "A deploy cannot give itself power" against creating an app from a template, which grants the modules its code requires and declares. Intended? See [Grant a template's modules when it is created](decisions/030-grant-a-templates-modules-when-it-is-created.md).
5. **Cron once, even when a node is lost.** The story says an occurrence runs once "including when a node is lost". The code claims an occurrence before running it, so one claimed by a node that then dies is not run, and minutes with no node up are skipped. Is at-most-once wanted, or a retry? See [Run work on a schedule](stories/024-run-work-on-a-schedule.md). Decision in Jira: [NEOC-564](https://flying-dice.atlassian.net/browse/NEOC-564).
6. **Pure Luau vs platform-owned adapters.** "An app can use no module by default" against an adapter's fixed module list plus granted hosts, decided by whoever installs it with the API token. Should adapters have per-module grants like apps? See [Install a telemetry adapter](stories/036-install-a-telemetry-adapter.md).
7. **Per module only vs host grants and read-only shares.** "grants are per module only" against adapters' host grants and `access: read` shares. Where does a person see them?
8. **"Source belongs to the project" vs a node setting.** "no platform-wide connections, no node flags" against `--source-poll-secs` (60 s) and the fixed host kinds listed by `GET /api/sources`. Is a node-wide poll interval acceptable? See [Keep the source with the project](decisions/007-keep-the-source-with-the-project.md).
9. **Native modules on every node.** "Every node needs them" against a grant that is refused only by the node that receives it, while another node lacking the module fails to load the app (logged). Should a grant wait until every live node has it? See [Install native modules on a node](stories/014-install-native-modules-on-a-node.md). Moot since 2026-12-08: no node installs native modules ([decision 040](decisions/040-native-modules-travel-only-in-an-apps-ntar.md)); the question returns, per `.app.ntar`, with NEOC-768.
10. **Native modules vs zero trust.** A native module runs "with the process's full power" yet is granted per app like a pure module. Should it carry a stronger warning or approval? Open for NEOC-768: until then no app loads one ([decision 040](decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).
11. **Identity shelved vs multi-tenant auth.** "Identity ... is shelved" against rc1's open item "multi-tenant auth". Today there is one bearer token with no scopes. Is multi-tenant control-plane auth in the first release?
12. **Open API when no token is set.** "none needed when it isn't set" against "Zero trust by default". The node warns only when it listens beyond loopback and starts anyway. Should it refuse? See [Check that a node is healthy](stories/037-check-that-a-node-is-healthy.md).
13. **Telemetry: Luau only vs other runtimes.** "telemetry takes Luau adapters only ... WASM adapters were dropped" against the spike's WASM component and gRPC sidecars, and the README's native adapters "next". See [Telemetry takes Luau adapters only](decisions/006-telemetry-takes-luau-adapters-only.md).
14. **The spike vs current decisions.** Resolved: the spike (`docs/spike.md`) was retired so it is not read as a requirement; it remains in the repository's history.
15. **Binary assets.** "Files are text only today; `neocloud deploy` and `dev` skip anything that isn't UTF-8" against package forms that can hold an image under `public/`. The code drops non-text files (the API and MCP say nothing), and static types are only html, css, js, json and svg. Is a static image a supported part of an app? See [Deploy as a zip, a tarball or a single file](stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md). Decision in Jira: [NEOC-566](https://flying-dice.atlassian.net/browse/NEOC-566).
16. **Per-app SQL logins vs connection limits.** Each app holds up to 4 connections per node (closed after 30 s idle) on its own login; Postgres has a fixed limit. How many apps and nodes are supported, and what does an app see at the limit? See [Use my own SQL database](stories/022-use-my-own-sql-database.md).
17. **Revoking a share needs a deploy.** A share is removed only when the owner deploys a manifest without it. Is there a way to revoke without a deploy?
18. **KV sharing is all-or-nothing.** `access: read` is per resource, not per app, and keys are not owned by the writer: can any app that a namespace is shared with overwrite another app's entry? See [Share resources and import them by URI](stories/020-share-a-resource-and-bind-to-another-app-s.md).
19. **Source port vs hosts.** "S3 next" against tokens that are "read access to contents" (GitHub) and `read_api` (GitLab). What credentials does an S3 source use, and where are they entered?
20. **Webhook secret rotation.** The secret is made once and kept when the source changes; there is no rotation and no delivery history. Removing the app from the catalog and adding it again makes a new URL (and deletes the release records). Gap in [Keep an app in step with its releases](stories/016-keep-an-app-in-step-with-its-releases.md).
21. **Stale README and handover details.** Resolved: the README and the handover now describe the Environment page as a list with an Add module dialog and a confirmation, accepting a release as setting the grants to what it declares, "declared and granted" as the grant alone deciding (question 1), the 10 s default call budget (compose.yaml sets 5 s), the MCP tools, SQL passwords derived from a random platform secret, links and hidden files dropped rather than refused, and `neocloud deploy` printing `<url>/apps/<app>/`; the MCP `list_adapters` description no longer says WASM.
22. **Dependency on neoc.** Module loading and packaging are specified in the [neoc requirements](../../neoc/requirements/index.md); contradictions between the two vaults are tracked there and here.
23. **Repository location.** Whether NeoCloud stays a crate in neoc or moves to its own repository is undecided (handover item 1). Decision in Jira: [NEOC-567](https://flying-dice.atlassian.net/browse/NEOC-567).
24. **An app can't be removed.** Resolved on 2026-12-03: `DELETE /api/apps/<app>`, `neocloud apps rm`, the MCP tool `delete_app` and the console's Delete on an app's Overview remove an app and everything it owns, and are refused while other apps have exact references to what it shares unless forced. See [Delete an app and everything it owns](decisions/038-delete-an-app-and-everything-it-owns.md) and [Delete an app](stories/038-delete-an-app.md).

### Console screens that need the prototype stage

Each console screen below has only a first sketch, made from the screens as built. The Swift prototype stage (the `swift-prototypes` skill) comes later and replaces it; none is ready for development until then.

- [Console: Projects](designs/003-console-projects.md)
- [Console: Releases and a held release](designs/004-console-releases.md)
- [Console: Environment modules](designs/005-console-environment-modules.md)
- [Console: Cluster](designs/006-console-cluster.md)
- [Console: an app's pages](designs/007-console-app-pages.md) (Overview, Code, Deployments, Key-value, SQL, Queues, Logs)
- [Console: Adapters](designs/008-console-adapters.md)

## Reference Links

- `crates/neocloud/README.md`, and the NeoCloud section of the repository `CLAUDE.md`.
- `examples/README.md` and `examples/neocloud-demo/README.md`.
- [neoc requirements](../../neoc/requirements/index.md)
