# Production and development apps on one node

A namespace keeps a second copy of your apps on the same node, with its own data, routes, grants and deployments. Use one when you want to deploy a development copy directly and leave production as it is. Apps you deployed before namespaces existed are in the default namespace and keep their names, routes and data.

Name a namespace with 1 to 16 lowercase letters and digits, starting with a letter. An app in it has a qualified name, `<namespace>~<app>`. Pass the qualified name, or the bare name with `--namespace`:

```sh
neocloud deploy notes/ --namespace dev            # creates or updates dev~notes; notes is untouched
neocloud logs dev~notes
NEOCLOUD_NAMESPACE=dev neocloud secret set notes API_KEY
curl -X POST http://127.0.0.1:8080/api/apps/dev~notes/deployments -H 'content-type: application/zip' --data-binary @notes.zip
```

`dev~notes` shares nothing with `notes`: its revisions, grants, secrets, variables, KV, cache, queues, cron, logs, SQL schema and catalog source are its own. Deleting or rolling back `dev~notes` leaves `notes` as it was. The console's Projects page shows each app's namespace.

**Write the same code for every namespace.** The app names an app writes are relative to its own namespace. In `dev`, `require("kv://apps/registry")` reaches the registry of `dev~apps`, a `share` of `["agents"]` reaches `dev~agents`, and `"*"` reaches every app in `dev` and nothing outside it. `resource_allowlist` patterns work the same way. An app cannot reach another namespace. `require("neocloud:node").app()` returns the bare name, and no module tells an app its namespace: the same code behaves the same in every one.

**Give the namespace its own address.** An app's absolute links, such as `/apps/todos/`, would leave the namespace on the main listener. Serve the namespace on a listener of its own instead:

```sh
neocloud serve --namespace-listen dev=127.0.0.1:8081      # or NEOCLOUD_NAMESPACE_LISTEN=dev=127.0.0.1:8081,qa=127.0.0.1:8082
```

On `127.0.0.1:8081`, `/apps/todos/` is `dev~todos`, `/apps/todos@<revision>/` is one of its revisions, and `todos.<app domain>` routes there too. That listener serves no console, control API or MCP. Manage the namespace through the main listener, where `/apps/dev~todos/` also reaches the app. Host names of the form `<app>.<namespace>.<domain>` are not offered. A deploy answers with a `preview` that opens the new revision: its host name on the namespace's listener when it has one (`http://<revision>.todos.<app domain>:8081/`, by the port the listener is bound to, so `dev=0.0.0.0:0` works too), otherwise at `/apps/dev~todos@<revision>/` on the main listener. The console's Open buttons for a namespaced app go to its listener as well.

**Give development a host name of its own.** Browsers share cookies across ports, so on one host name a development login can replace production's session. Behind a proxy, add the URL people reach the listener at: `--namespace-listen dev=127.0.0.1:8081=https://dev.example.com`. It is an origin with no path: an app's absolute links start at its root. Previews and the console's links then use that URL. When the node stops, requests already in flight on every listener finish first.

**Upgrade every node first.** In a cluster, a node from before namespaces reads a namespaced app's resource names in the default namespace when it runs that app's queue or cron work. Finish upgrading every node before deploying into a namespace.

**Keep names short enough for Postgres.** An app's SQL role is `nc_app_` followed by its qualified name, and a named database adds `.<database>`. A deploy is refused before anything is stored when a role would exceed Postgres's 63 bytes. [What a namespace keeps apart, and its limits](log/2026-12-12-namespaces-on-one-node.md)

Not yet offered: sharing between namespaces, deleting a whole namespace at once (delete its apps), and a token per namespace. [Story 045](../../crates/neocloud/requirements/stories/045-run-the-same-apps-in-separate-namespaces.md) · [Decision 043](../../crates/neocloud/requirements/decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)
