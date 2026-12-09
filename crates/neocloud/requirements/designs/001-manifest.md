---
type: design
---

# The app manifest (neocloud.json)

## API proposal

The manifest is `neocloud.json` at an app's root. It declares resources, exports and the resource allowlist. Module requests go through the operator’s grants. [Let direct deploys propose and people decide](../decisions/015-let-direct-deploys-propose-and-people-decide.md)

### Domain model

| Field | Visibility | Meaning |
|---|---|---|
| `app` | Public | The app's name and URL segment. |
| `name`, `version`, `description` | Public | Catalog display only; used in release archives. |
| `entry` | Public | The Luau file that runs first (default `main.luau`). Also written `main`, as in a neoc project. |
| `vars` | Public | Plain variables read with `neocloud:env`. Not secret. |
| `http_concurrency` | Public | Number of HTTP requests each VM can admit concurrently, 1–32. Defaults to 1. |
| `crons` | Public | Five-field UTC cron expressions that call the schedule handler. |
| `queues` | Public | Queues the app consumes, with `max_retries` (default 3); `share` makes one available to others. Names are letters, digits, `-` and `_`, 48 at most. |
| `apis` | Public | Modules the code requires. A request, not a grant. Also written `allow`, as in a neoc project. A platform module may be written `neocloud:http` or `@neocloud/http`: one module, listed once; `@lute/crypto` gives `digest` and `hash` only ([decision 041](../decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)). |
| `resources` | Public | Named `kv` and `sql` resources the app owns, each with `share` (`"*"` or a list of apps) and optional `access: "read"`. |
| `resource_allowlist` | Public | Exact URIs and glob patterns that this app may import. |
| `exports` | Public | Flat function names with optional `share`. The entry module returns the functions in a table keyed by these names. |
| Grants | **Private** | Held by the platform, per app and module. Never read from the manifest. |
| Secrets | **Private** | Never in the manifest. |

There is deliberately no field for module folders, native paths or a package path: modules are found as Lua 5.1 §5.3 finds them ([Load modules the way Lua 5.1 does](../decisions/013-load-modules-as-lua-51-does.md)).

### Example

```json
{
  "app": "notes",
  "name": "Notes",
  "version": "1.2.0",
  "description": "An iPad-style notes app",
  "entry": "main.luau",
  "vars": { "GREETING": "hello" },
  "crons": ["*/5 * * * *"],
  "queues": { "jobs": { "max_retries": 3, "share": ["indexer"] } },
  "apis": ["neocloud:http", "neocloud:kv", "neocloud:sql", "@neoc/json"],
  "resources": { "kv": { "catalog": { "share": ["indexer"], "access": "read" } } },
  "resource_allowlist": ["kv://apps/registry", "ipc://*/tools_*"],
  "exports": { "create_note": { "share": ["indexer"] } }
}
```

### Refusals

| When | Result |
|---|---|
| A module NeoCloud does not offer, or one listed twice | The deploy is refused, naming the module. |
| An unknown key inside `resources`, an export or a resource's share block | The deploy is refused, naming the key. An unknown key at the top level is ignored without a message. |
| A cron that is not five fields, a queue, resource or export name with other characters, two SQL names that differ only by `-` against `_`, or a bundle over 8 MiB | The deploy is refused with what to change. |
| A native library in the package | The deploy is refused: an app's package carries none, and NeoCloud loads no native module until an app carries its own in its `.app.ntar` (NEOC-768, [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)). |
| Invalid URI or glob in `resource_allowlist`, or a named binding in a new deployment | The deploy is refused with what to change. |
| A resource the owner has withdrawn, a resource the owner does not share, or an undeployed owner | The import or operation raises an error at use time. Deployment does not depend on other apps being present. |
| A declared module not yet granted | The deploy succeeds; the module is pending and `require` fails until granted. |

## Resource URI contract

A URI uses one of `kv://<app>/<namespace>`, `sql://<app>/<database>`, `queue://<app>/<queue>` and `ipc://<app>/<function>`. App names use lowercase letters, digits and inner hyphens. Resource names use ASCII letters, digits, hyphens and underscores. The implicit KV and SQL storage is available at `@default` and keeps its existing data. Named KV and SQL resources retain their scopes. An app can import its own queues without declaring each one in `queues`. Cross-app queue imports require a queue declaration with sharing permission.

An allowlist entry may contain `*` for any sequence or `?` for one character in either the app or resource segment. A wildcard never crosses a slash and schemes are literal. `require` takes a concrete URI, including when app code builds the URI dynamically. App-local Lua modules can import resources at their top level. Consumer permissions are checked against the running revision and cross-app permissions against the provider's active revision on each use.

The resource methods are the typed KV, SQL and queue interfaces. For `ipc://` a provider exports only the functions declared in the manifest. Cross-app calls run the active provider revision in an isolated VM using the provider’s grants, environment and call limits. Each call gets a fresh provider VM and an app can keep state in its platform resources. They accept plain JSON-compatible values or JSON handles and return scalars and JSON handles. Functions and platform handles cannot cross the boundary. Tool discovery and naming conventions are app-level behavior.

An exact, currently authorized cross-app reference counts for the deletion safeguard. Glob permissions can name providers that do not exist and never block deletion. A historical required binding still counts for that safeguard.

## Notes

Checked against the code: the earlier proposal said every unknown key is refused; only keys inside `resources`, their share blocks and `exports` are. Files outside `*.luau`, `*.lua` and `public/` are not part of the app, and a file that is not UTF-8 text is left out.

A catalog archive adds `name`, `version` and `description`. The other fields are the same, so one file serves both direct deploys and releases.

## Related

- Story: [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- Story: [Deploy an app from a folder](../stories/003-deploy-an-app-from-a-folder.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Story: [Develop with a local node that redeploys on save](../stories/008-develop-with-a-local-node-that-redeploys-on-save.md)
- Story: [Start an app from a template](../stories/009-start-an-app-from-a-template.md)
- Story: [Split an app across files](../stories/010-split-an-app-across-files.md)
- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Share resources and import them by URI](../stories/020-share-a-resource-and-bind-to-another-app-s.md)
- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Story: [Use my own SQL database](../stories/022-use-my-own-sql-database.md)
- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [Run work on a schedule](../stories/024-run-work-on-a-schedule.md)
- Story: [Set variables and secrets](../stories/025-set-variables-and-secrets.md)
- Decision: [Let owners opt in to sharing](../decisions/010-let-owners-opt-in-to-sharing.md)
- Decision: [Keep every revision, named by its content](../decisions/026-keep-every-revision-named-by-its-content.md)
