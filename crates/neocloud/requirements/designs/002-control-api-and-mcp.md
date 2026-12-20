---
type: design
---

# Control API and MCP operations

## API proposal

The control surface as the node serves it today, with the intended changes marked. REST under `/api`, MCP at `/mcp`. Every route except `/api/healthz` and the webhook needs `Authorization: Bearer <token>` when the node has an API token; the console's files and the apps are outside it. Each MCP tool does what its REST route does with the same refusals. Everything here is public.

### Domain model

| Type | Visibility | What it is |
|---|---|---|
| `App` | Public | A name (lowercase letters, digits, inner hyphens, 48 at most), its live `Revision`, owned resources, exports, an allowlist and optional source. |
| `Revision` | Public | An immutable stored bundle: a 16-digit content id, a label, a time, and the release it was built from, if any. |
| `Grant` | Public | One module granted to one app, with who granted it (`console`, `cli`, `dev`, `mcp`, `install`); every grant and revoke is also kept in the app's history (`GET /api/apps/<app>/grants-history`, MCP `grant_history`). |
| `Release` | Public | A version found at an app's source, with status `available`, `building`, `deployed`, `preview`, `needs-approval`, `superseded`, `failed` or `no-asset`. |
| `Node` | Public | A running node: name, `healthy`, heartbeat age, loaded apps (revision, VMs, memory, idle seconds, load time, where loaded from) and native modules. |
| `Adapter` | Public | An installed Luau telemetry adapter: name, port, digest, config, granted hosts, active, size, install time. |
| `Secret` | Public (name only) | The value is **private**, write-only. |
| Cluster key, source tokens, webhook secrets, database passwords | **Private** | Never returned. A source's view says only that a token is stored. |

### Methods: REST

| Operation | Route | Notes |
|---|---|---|
| Health | `GET /api/healthz` | no token; 200 `{ok, node}` or 503 `postgres: …` |
| Platform | `GET /api/platform` | `node`, `namespaces` (for each namespace with a listener of its own: the `port` it is bound to and its public `url`, or `null`), `adapters` per port, `modules` (platform, library, native), `limits` (`call_budget_ms`, `vm_memory_mb`, `pool_size`, `idle_evict_secs`, `bundle_bytes`), `security` (`api_token`, `secrets_encrypted`) |
| Cluster | `GET /api/cluster` | `served_by`, `nodes` |
| Apps | `GET /api/apps` | `{apps: {name: revision}}` |
| Projects | `GET /api/projects` | each app of every namespace with `app` (its qualified name), `namespace` (empty for the default) and `name` (bare), its revision, what it holds, source and held release |
| Templates | `GET /api/templates`; `POST /api/apps/{app}/init` `{template}` | 201; 409 `there is already an app called <app>`; grants the template's modules |
| Deploy | `POST /api/apps/{app}/deployments` | body a package (zip, tar.gz or bundle file, up to 64 MiB; `?label=`, `?grant_declared=true`, `?granted_by=`) or JSON (`label`, `files`, `entry`, `vars`, `crons`, `queues`, `resources`, `resource_allowlist`, `exports`, `apis`, `grant`, `grant_declared`, `granted_by`); 201 `{app, revision, label, preview, granted, pending}` |
| Revisions | `GET /api/apps/{app}/deployments`; `GET .../deployments/{revision}` | list newest first with `active` and `release`; one revision's bundle |
| Roll back | `POST /api/apps/{app}/rollback` `{revision}` | full id; 404 `no such revision` |
| Delete | `DELETE /api/apps/{app}[?force=true]` | `{app, deleted, unbound}`; 404 for an unknown app; 409 naming apps with exact, authorized references, unless forced ([Delete an app](../stories/038-delete-an-app.md)) |
| Invoke | `POST /api/apps/{app}/invoke` `{method, path, body, headers, revision}` | `{status, node, headers, body, truncated}`; body cut at 64 KiB |
| Grants | `GET\|PUT\|POST /api/apps/{app}/grants`; `POST\|DELETE .../grants/{module}` | view is `{app, granted, declared, pending, offered}`; `PUT` replaces, `POST` adds; `by` is `console`, `cli` or `dev`; 400 for a module not offered or a native one this node lacks; 404 for an unknown app |
| Secrets | `GET /api/apps/{app}/secrets`; `PUT\|DELETE .../secrets/{name}` `{value}` | names only |
| KV | `GET /api/apps/{app}/kv?namespace=&prefix=`, `DELETE /api/apps/{app}/kv/{key}?namespace=` | up to 1,000 entries; a delete answers 204, or 404 when there was no such key |
| SQL | `POST /api/apps/{app}/sql` `{sql, params, rows}` | as the app's login; 400 on a failing statement |
| Logs | `GET /api/apps/{app}/logs?after=&level=&limit=` | oldest first, limit 200 by default, 1,000 at most |
| Queues | `GET .../queues`; `POST .../queues/{queue}/messages` `{body, delay}`; `POST .../dead-letters/redrive` | `{adapter, pending, dead_letters}`; a delay is 0 to a day (more is refused with 400); redrive answers a count |
| Install app | `POST /api/installs` with JSON `{"name":"hello"}` | Fetch the configured source and deploy its newest stable release. Returns the catalogue deployment (201) or a hold with `needs_approval` (202). Unknown source or no stable release returns 404. |
| Install dependency | `POST /api/installs?app=hello&name=owner%2Frepo` with `Content-Type: application/vnd.neoc.app+ntar` and the sealed app bytes | The caller resolves the named package and seals the source for the `target` returned by `GET /api/platform`. The name labels the revision. Only existing apps accept installs. Returns the sealed deployment (201), including its revision, granted and pending modules. It accepts no grant options. |
| Conditional dependency install | Add `base_revision=<revision>` to the sealed install query | Read `GET /api/apps` before preparing the package. Send the app's active revision, or `base_revision=` when the configured app has no live revision. A different active revision at admission returns 409. Rolling back to the supplied revision satisfies the condition. The rejected revision is never stored and grants remain intact. Clients may omit the condition for unconditional admission. |
| Source kinds | `GET /api/sources` | the host kinds this node can use |
| Source | `PUT\|GET\|DELETE /api/apps/{app}/source` | `PUT` takes `kind`, `url`, `location`, `token`, `asset`, `auto_deploy`, `previews`; 400 with the host's refusal |
| Sync | `POST /api/apps/{app}/source/sync` | |
| Release actions | `POST .../source/releases/{tag}/deploy\|preview\|accept` | 201 live, or 202 `{needs_approval, extra}` for a held release |
| Webhook | `POST /api/webhooks/{app}/{token}` | no bearer token; 202 `{fetching: app}`; 404 for an unknown app or wrong secret |
| Adapters | `GET\|POST /api/adapters`; `DELETE /api/adapters/{name}`; `POST /api/adapters/{name}/{action}` | install takes `name`, `port` (`telemetry`), `source`, `config`, `grants`, `activate`; the action is `activate` or `deactivate` |
| MCP | `POST /mcp` | JSON-RPC |

`{app}` is an app's name: a bare name for the default namespace, or `<namespace>~<app>` for an app in a namespace (a namespace is 1–16 lowercase letters and digits, starting with a letter); MCP's `app` argument takes the same ([Put apps in namespaces by a qualified name](../decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)). A deploy is refused with 400 when the qualified name would make the app's SQL role, or a named database's, longer than 63 bytes.

Errors are `{ "error": "<message>" }` with 400 for a request to change, 401 without the token, 404 for something unknown, 409 for a name taken, 422 for a malformed deployment, 502 for an app a node cannot load and 500 for a platform failure.

### Methods: MCP tools (35)

`platform_info` (the same as `GET /api/platform`), `cluster_status`, `list_apps`, `list_projects`, `init_app`, `delete_app` (`force`), `list_revisions`, `get_revision`, `deploy_app` (`files`, `label`, `entry`, `vars`, `crons`, `queues`, `apis`, `resources`, `resource_allowlist`, `exports`, `grant`, `grant_declared`), `rollback_app`, `invoke_app`, `read_logs`, `add_source`, `remove_source`, `catalog_app`, `sync_releases`, `deploy_release` (`preview: true` stores a preview), `accept_release`, `list_grants`, `set_grants` (replaces), `grant_module`, `revoke_module`, `grant_history`, `list_secrets`, `set_secret`, `delete_secret`, `kv_list` and `kv_delete` (`namespace`: the default one when absent), `sql`, `send_queue_message`, `queue_status`, `redrive_dead_letters`, `list_adapters`, `install_adapter`, `set_adapter_active`, `remove_adapter`.

Not available through MCP: a package body for a deploy (a `.zip`, `.tar.gz` or bundle file). A tool that changes something names the app in its answer, and an unknown tool names the tools that exist. Installing an adapter through MCP runs code on the platform exactly as the REST route does, behind the same token ([Install a telemetry adapter](../stories/036-install-a-telemetry-adapter.md)).

### Event types

None are public. Requests and responses only; the console polls (between 1 s and 15 s) and logs are read with `after`.

### Examples

| Call | Result |
|---|---|
| `deploy_app` with a manifest asking for `neocloud:kv` and no grant | `{ "revision": "af6e32848b218a57", "granted": [], "pending": ["neocloud:kv"] }` |
| `deploy_release` for a release that asks for more | `{ "needs_approval": true, "extra": ["neocloud:sql"], "live": false }` (202 over REST) |
| `accept_release` | `{ "live": true, "revision": "9c01b7…" }`; the app's grants are now exactly what the release declares |
| `grant_module` for a module NeoCloud does not offer | Error: `` `@neoc/compile` isn't a module NeoCloud offers to apps `` |
| A `require` of an ungranted module | `@neoc/time isn't granted to notes: declare it in neocloud.json "apis" and grant it (console: Environment)` |

### Decided by the user, and built

- Grants, revokes and acceptances made through MCP are recorded as made by `mcp`, written to the app's log and shown per app in the console ([Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)).
- A rollback that needs a module the app no longer has is held for approval (`POST /api/apps/<app>/rollback` answers `held: true` with `extra`; `accept: true` grants and rolls back), and an older held release is superseded ([Hold only the newest release](../decisions/036-hold-only-the-newest-release-and-hold-risky-rollbacks.md)).

## Rationale

- One operation list for people, scripts and agents so nothing is possible only in the console; the gaps above are gaps to close.
- Webhooks live under `/api/webhooks` with a secret in the path, because a delivery is never trusted ([Let the webhook only trigger a fetch](../decisions/008-let-the-webhook-only-trigger-a-fetch.md)).
- All under `/api` ([Serve controller APIs under /api](../decisions/022-serve-the-control-surface-under-api-and-mcp.md)).

## Open points

A node with no API token leaves the whole control surface open; see the index Open Questions.

## Related

- Story: [Deploy an app from a folder](../stories/003-deploy-an-app-from-a-folder.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Story: [Deploy live on every node at once](../stories/005-deploy-live-on-every-node-at-once.md)
- Story: [Preview a revision before it is live](../stories/006-preview-a-revision-before-it-is-live.md)
- Story: [Roll back to an earlier revision](../stories/007-roll-back-to-an-earlier-revision.md)
- Story: [Start with no modules and grant what an app needs](../stories/011-start-with-no-modules-and-grant-what-an-app-needs.md)
- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Add an app from releases](../stories/015-add-an-app-from-releases.md)
- Story: [Keep an app in step with its releases](../stories/016-keep-an-app-in-step-with-its-releases.md)
- Story: [Hold a release that asks for more modules](../stories/018-hold-a-release-that-asks-for-more-modules.md)
- Story: [Use a fast cache and swap its backend](../stories/026-use-a-fast-cache-and-swap-its-backend.md)
- Story: [Move queues onto Kafka](../stories/027-move-queues-onto-kafka.md)
- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
- Story: [Operate NeoCloud as an agent](../stories/030-operate-neocloud-as-an-agent.md)
- Story: [Reach an app by path or by its own host name](../stories/035-reach-an-app-by-path-or-by-its-own-host-name.md)
- Story: [Install a telemetry adapter](../stories/036-install-a-telemetry-adapter.md)
- Story: [Delete an app](../stories/038-delete-an-app.md)
- Story: [Check that a node is healthy](../stories/037-check-that-a-node-is-healthy.md)
- Decision: [Let MCP change grants, and log who did](../decisions/037-let-mcp-change-grants-and-log-who-did.md)
- Decision: [Serve controller APIs under `/api`, webhooks under `/api/webhooks`, MCP at `/mcp`](../decisions/022-serve-the-control-surface-under-api-and-mcp.md)
- Story: [Run the same apps in separate namespaces](../stories/045-run-the-same-apps-in-separate-namespaces.md)
- Decision: [Put apps in namespaces by a qualified name](../decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)
