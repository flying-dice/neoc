---
type: design
---

# The app manifest (neocloud.json)

## API proposal

The manifest is `neocloud.json` at an app's root. It is a proposal: it **requests** modules and resources; people decide ([Let direct deploys propose and people decide](../decisions/015-let-direct-deploys-propose-and-people-decide.md)). Everything here is public.

### Domain model

| Field | Visibility | Meaning |
|---|---|---|
| `app` | Public | The app's name and URL segment. |
| `name`, `version`, `description` | Public | Catalog display only; used in release archives. |
| `entry` | Public | The Luau file that runs first (default `main.luau`). Also written `main`, as in a neoc project. |
| `vars` | Public | Plain variables read with `neocloud:env`. Not secret. |
| `crons` | Public | Five-field UTC cron expressions that call the schedule handler. |
| `queues` | Public | Queues the app consumes, with `max_retries` (default 3); `share` makes one available to others. Names are letters, digits, `-` and `_`, 48 at most. |
| `apis` | Public | Modules the code requires. A request, not a grant. Also written `allow`, as in a neoc project. |
| `resources` | Public | Named `kv` and `sql` resources the app owns, each with `share` (`"*"` or a list of apps) and optional `access: "read"`. |
| `bindings` | Public | Other apps' shared resources the app uses: `{ "kv" \| "sql" \| "queue": "<owner>/<resource>", "optional": true }`. |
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
  "apis": ["neocloud:http", "neocloud:kv", "neocloud:sql", "lib:json"],
  "resources": { "kv": { "catalog": { "share": ["indexer"], "access": "read" } } },
  "bindings": { "APPS": { "kv": "apps/registry", "optional": true } }
}
```

### Refusals

| When | Result |
|---|---|
| A module NeoCloud does not offer, or one listed twice | The deploy is refused, naming the module. |
| An unknown key inside `resources`, a resource's share block or a binding | The deploy is refused, naming the key. An unknown key at the top level is ignored without a message. |
| A cron that is not five fields, a queue, resource or binding name with other characters, two SQL names that differ only by `-` against `_`, or a bundle over 8 MiB | The deploy is refused with what to change. |
| A native library in the package | The deploy is refused: native modules are installed by the node operator. |
| A binding the owner does not share, a missing resource, or an undeployed owner | The binder's deploy is refused with the reason, unless `optional`. |
| A declared module not yet granted | The deploy succeeds; the module is pending and `require` fails until granted. |

## Notes

Checked against the code: the earlier proposal said every unknown key is refused; only keys inside `resources`, their share blocks and `bindings` are. Files outside `*.luau`, `*.lua` and `public/` are not part of the app, and a file that is not UTF-8 text is left out.

A catalog archive adds `name`, `version` and `description`. The other fields are the same, so one file serves both direct deploys and releases.

## Related

- Story: [Run one node with no external services](../stories/001-run-one-node-with-no-external-services.md)
- Story: [Deploy an app from a folder](../stories/003-deploy-an-app-from-a-folder.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Story: [Develop with a local node that redeploys on save](../stories/008-develop-with-a-local-node-that-redeploys-on-save.md)
- Story: [Start an app from a template](../stories/009-start-an-app-from-a-template.md)
- Story: [Split an app across files](../stories/010-split-an-app-across-files.md)
- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Share a resource and bind to another app's](../stories/020-share-a-resource-and-bind-to-another-app-s.md)
- Story: [Store values by key](../stories/021-store-values-by-key.md)
- Story: [Use my own SQL database](../stories/022-use-my-own-sql-database.md)
- Story: [Run background work from a queue](../stories/023-run-background-work-from-a-queue.md)
- Story: [Run work on a schedule](../stories/024-run-work-on-a-schedule.md)
- Story: [Set variables and secrets](../stories/025-set-variables-and-secrets.md)
- Story: [Let apps register in the desktop](../stories/034-let-apps-register-in-the-desktop.md)
- Decision: [Let owners opt in to sharing](../decisions/010-let-owners-opt-in-to-sharing.md)
- Decision: [Keep every revision, named by its content](../decisions/026-keep-every-revision-named-by-its-content.md)
