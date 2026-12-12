---
type: design
---

# Command line and node settings

## API proposal

The command line, the node's flags and environment variables, and their defaults, as the binary has them. Everything here is public. Every `serve` and `dev` flag also reads the `NEOCLOUD_*` variable named beside it; an empty text value means unset.

### Commands

| Command | What it does |
|---|---|
| `neocloud` / `neocloud serve [flags]` | Run a node: console, control API, MCP and every app. A bare flag list means `serve`. |
| `neocloud dev [dirs…] [flags]` | A local node (embedded database in `./.neocloud`, node `local`) that deploys each folder, grants what it declares, redeploys on save and prints the logs. |
| `neocloud init <dir> [-t template] [--force]` | Write an app from a bundled template (`hello`). |
| `neocloud deploy [dir\|file] [-l label] [--grant-declared] [--app APP]` | Deploy a folder, `.zip`, `.tar.gz` or bundle file; `--app` names the app to deploy to (qualified or bare) instead of the manifest's `app` or the path's name. |
| `neocloud install <name> [--app APP [--dir DIR]]` | Install a configured catalogue release. With `--app`, read the active revision, then use the local project (current directory by default) and matching `neoc` to install and seal the package. If the live revision differs at admission, the CLI reports a conflict. Reconcile the local app source before retrying. |
| `neocloud apps` | List apps and their live revisions. |
| `neocloud logs <app> [-f]` | The newest 200 lines; `-f` keeps printing. |
| `neocloud secret set <app> <name> [value]` / `list <app>` / `delete <app> <name>` | Write-only secrets; the value comes from the argument or standard input. |
| `neocloud rollback <app> <revision>` | Make an earlier revision live. |

The client commands take `--url` (`NEOCLOUD_URL`, default `http://127.0.0.1:8080` only when neither is given; a blank one is refused) and `--token` (`NEOCLOUD_TOKEN`). The ones that name an app (`deploy`, `install`, `apps rm`, `logs`, `secret`, `rollback`) take a qualified name, `<namespace>~<app>`, or `--namespace <namespace>` (`NEOCLOUD_NAMESPACE`), which puts the bare name they are given (or, for `deploy`, the manifest's) in that namespace; a qualified name in another namespace is refused. `NEOCLOUD_NAMESPACE` is read only when neither command level has `--namespace`; an empty or invalid one is refused, as an empty `--namespace` is, so only an absent setting means the default namespace. `neocloud apps --namespace <namespace>` lists that namespace's apps (and `apps --namespace <namespace> rm <app>` deletes one of them, as `apps rm <app> --namespace <namespace>` does: `rm` takes the node, token and namespace given on either side of it, and two different values for one are refused); `neocloud apps` lists every app by its qualified name.

### Node settings and defaults

| Flag | Variable | Default | Meaning |
|---|---|---|---|
| `--node` | `NEOCLOUD_NODE` | the host name | Name shown in `x-neocloud-node` and the cluster view |
| `--listen` | `NEOCLOUD_LISTEN` | `127.0.0.1:8080` (the container: `0.0.0.0:8080`) | One address for the API, MCP, console and apps |
| `--database-url` | `NEOCLOUD_DATABASE_URL` | none: an embedded Postgres | The shared platform store |
| `--data-dir` | `NEOCLOUD_DATA_DIR` | `~/.neocloud` (`./.neocloud` for `dev`) | Bundle cache and embedded database |
| `--namespace-listen` | `NEOCLOUD_NAMESPACE_LISTEN` (comma-separated) | none | `<namespace>=<address>[=<public URL>]`, repeatable (the public URL, an `http://` or `https://` origin with no path, user, query or fragment, is where people reach the listener: previews and the console's links use it; a path prefix would lose the apps' absolute links to the main listener): a listener serving only that namespace's apps by their bare names (`/apps/<app>/…`, previews, host names under the app domain), with no console, control API or MCP; a namespace may have one |
| `--app-domain` | `NEOCLOUD_APP_DOMAIN` | `localhost` | Host suffix for `<app>.<domain>` and `<revision>.<app>.<domain>` |
| `--bundle-cache` | `NEOCLOUD_BUNDLE_CACHE` | `<data-dir>/bundles` | Local copy of bundles |
| `--pool-size` | `NEOCLOUD_POOL_SIZE` | 2 (1 to 32) | VMs per loaded app per node |
| `--idle-evict-secs` | `NEOCLOUD_IDLE_EVICT_SECS` | 120 | Idle time before an app is unloaded |
| `--poll-secs` | `NEOCLOUD_POLL_SECS` | 5 | Refresh of active revisions if an announcement is missed |
| `--call-budget-ms` | `NEOCLOUD_CALL_BUDGET_MS` | 10,000 (compose: 5,000; at least 100) | Longest one call into an app |
| `--vm-memory-mb` | `NEOCLOUD_VM_MEMORY_MB` | 64 (8 to 4,096) | Heap per VM |
| `--cluster-key` | `NEOCLOUD_CLUSTER_KEY` | a single node (embedded Postgres): one it makes on its first start, in `<data-dir>/cluster.key`; a cluster node: none, secrets stored as plain text, with a loud warning | Encrypts secrets and source tokens; the same on every node |
| `--api-token` | `NEOCLOUD_API_TOKEN` | none: the control API is open | Bearer token for `/api` and `/mcp` |
| `--valkey-url` | `NEOCLOUD_VALKEY_URL` | none: cache on Postgres | Cache on Valkey |
| `--kafka-brokers` | `NEOCLOUD_KAFKA_BROKERS` | none: queues on Postgres | Queues on Kafka (comma list) |
| `--kafka-partitions` | `NEOCLOUD_KAFKA_PARTITIONS` | 6 (1 to 64) | Partitions per topic |
| `--source-poll-secs` | `NEOCLOUD_SOURCE_POLL_SECS` | 60 (10 at least; 0 off) | Release polling per app |
| `--console-dir` | `NEOCLOUD_CONSOLE_DIR` | the embedded console | Console development |
| | `NEOCLOUD_TELEMETRY_STDOUT=1` | off | Also print every log record as a JSON line |
| | `LUA_CPATH` | not read | No longer read since NEOC-728: a node set with it logs so once and offers no native module ([decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)) |
| | `LUA_PATH` | the module default | Starting `package.path` for apps |
| | `NEOCLOUD_POSTGRES_DIR` | `~/.neocloud/postgres-server` | Where the embedded server's binaries live |

### Fixed limits

| Limit | Value |
|---|---|
| Uploaded or released archive | 64 MiB; 32 MiB of files; 2,000 entries; paths up to 240 characters |
| One revision's Luau and `public/` text | 8 MiB |
| Request body to an app | 8 MiB |
| SQL statement | 10 s; 4 connections per app per node, closed after 30 s idle |
| KV list | 100 by default, 1,000 at most |
| Queue delay | one day |
| Queue claim | 10 messages, hidden 30 s; retries wait 2 s doubling to 60 s; 3 retries by default |
| Cron | five fields, UTC, to the minute |
| Logs | kept 7 days; a line is 8,192 bytes at most |
| Heartbeat | every 5 s; missing after 15 s |
| Releases read per sync | 30 |
| Adapter | source 1 MiB; 10 s per batch; 64 MiB heap; answers up to 8 MiB |

### Examples

| Call | Result |
|---|---|
| `neocloud serve` | a node on `127.0.0.1:8080` with an embedded Postgres in `~/.neocloud` |
| `neocloud deploy examples/hello --url http://127.0.0.1:3100 --token dev-token` | `✓ hello is live as <revision>` and `http://127.0.0.1:3100/apps/hello/` |
| `neocloud deploy` with modules pending, off a terminal | the app is live; `! hello declares modules that aren't granted: …` and how to grant them |

### Errors

A failure prints what to change (for example, `` `Notes` can't be an app name: set "app" in neocloud.json ``). A build without the embedded database says `--database-url is required`.

## Notes

`compose.yaml` shows one cluster (Postgres, scalable nodes, a load balancer that serves apps and the API on separate ports of the same nodes); a single container is one `docker run`, and Valkey or Kafka is set by URL on the nodes. The split of ports is the load balancer's; every node serves everything on its one address.

## Related

- Story: [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- Story: [Keep an app within limits](../stories/033-keep-an-app-within-limits.md)
- Story: [Check that a node is healthy](../stories/037-check-that-a-node-is-healthy.md)
- Story: [Reach an app by path or by its own host name](../stories/035-reach-an-app-by-path-or-by-its-own-host-name.md)
- Decision: [Set fixed default limits for a call, memory and size](../decisions/028-set-fixed-default-limits.md)
- Decision: [Ship one binary from laptop to cluster](../decisions/023-support-local-and-cluster-with-one-binary.md)
- Story: [Run the same apps in separate namespaces](../stories/045-run-the-same-apps-in-separate-namespaces.md)
- Decision: [Put apps in namespaces by a qualified name](../decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)
