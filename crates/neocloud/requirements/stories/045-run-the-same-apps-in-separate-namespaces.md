---
type: story
importance: "Must have"
---

# Run the same apps in separate namespaces

As an operator, I want to deploy an app into a namespace, so that one node can run a production and a development copy of the same apps side by side, each with its own data, routes, grants and deployments, and so that I can deploy to development directly without touching production.

## Acceptance criteria

1. A namespace is named by 1–16 lowercase letters and digits, starting with a letter. Apps that are not in a namespace are in the **default namespace**, and they keep their names, routes and data exactly as before.
2. An app in a namespace is addressed by its **qualified name**, `<namespace>~<app>` (`dev~notes`). The control API, MCP and the command line accept a qualified name wherever they take an app. The command line also takes `--namespace <namespace>` (`NEOCLOUD_NAMESPACE`), which qualifies the app it is given, and `neocloud deploy --app <app>` deploys a folder or archive to the app it names, qualified or not, instead of its manifest's. `/api/projects` lists the apps of every namespace, each with its `namespace` (empty for the default) and its unqualified `name`.
3. Deploying `dev~notes` creates or updates an app that shares nothing with `notes`. It has its own revisions, grants and grant history, secrets and variables, KV, cache, queues, cron, logs, SQL schema and login role, and catalog source. A deploy, rollback, grant change or deletion in one namespace leaves every other namespace's apps as they were.
4. An app names other apps relative to its own namespace. In `dev`, `kv://apps/registry` is the `registry` of `dev~apps`, an export or a resource shared with `agents` is shared with `dev~agents`, and a share of `"*"` reaches every app in `dev` and no app outside it. The same holds for `resource_allowlist` patterns. An app cannot reach an app in another namespace.
5. A node serves a namespace's apps on a listener of their own with `--namespace-listen <namespace>=<address>[=<public URL>]` (`NEOCLOUD_NAMESPACE_LISTEN`, comma-separated, repeatable); the public URL is where people reach that listener, such as a host name of its own behind a proxy. On that listener, `/apps/<app>/…`, `/apps/<app>@<revision>/…` and host names under the app domain reach that namespace's apps, so an app's own absolute links (`/apps/todos/`) stay within its namespace. The listener serves no console, control API or MCP. On the main listener, `/apps/<namespace>~<app>/…` reaches a namespaced app. A deploy's `preview`, and a stored or reused catalog release's (a held release answers none: it may need a module it isn't granted yet), reaches the new revision of a namespaced app: `<public URL>/apps/<app>@<revision>/` when its namespace's listener has a public URL, `http://<revision>.<app>.<app domain>:<port>/` on that listener, by the port it is bound to, when it has none, and the path `/apps/<namespace>~<app>@<revision>/` on the main listener when the namespace has no listener. A catalog release of an app in the default namespace keeps its path preview, `/apps/<app>@<revision>/`. A node stopped with Ctrl-C or SIGTERM lets the requests in flight on every listener finish before it exits.
6. An app cannot tell which namespace it runs in. `require("neocloud:node").app()` returns its unqualified name, `neocloud:node` offers no namespace, and the same code answers the same in every namespace.
7. A deploy is refused, before anything is stored, when the qualified name would make the app's SQL login role, or a role of one of its named databases, longer than Postgres allows (63 bytes).
8. The console shows each app's namespace on the Projects page and opens a namespaced app's pages by its qualified name. Its links to a namespaced app itself open it on its namespace's listener when the node has one (its public URL, or plain HTTP on the console's host name and the listener's port; only a public URL with a host name of its own keeps the namespace's cookies apart from the main listener's, because browsers share cookies across ports), and the resources an app imports link to the apps of its own namespace.

**Status today:** all met. Criteria 1–7 are checked against a node, local and in the Docker image, by `spec/neocloud/test_045_namespaces.luau` (one test per criterion), and by unit tests of `neocloud_domain::app` and `resource` (names, qualifying, shares, SQL roles) and of the command line's `--namespace` and `--namespace-listen`. Criterion 8 is checked in the console by `console/features/045-run-the-same-apps-in-separate-namespaces.feature` (Karate, the Docker image), with a Storybook story for the namespace badge.

## Notes

Only Postgres's own catalog (`current_user`, `current_schema()`) names an app's qualified role; see decision 043, point 4.

A node from before namespaces reads a qualified app's bare resource names in the default namespace, so a cluster finishes upgrading every node before anything is deployed into a namespace.

"Namespace" here is the app namespace. A KV namespace, the named KV resource of one app, is unrelated and keeps its name.

## Related

- Decision: [Put apps in namespaces by a qualified name](../decisions/043-put-apps-in-namespaces-by-a-qualified-name.md)
- Story: [Reach an app by path or by its own host name](035-reach-an-app-by-path-or-by-its-own-host-name.md)
- Story: [Share resources and import them by URI](020-share-a-resource-and-bind-to-another-app-s.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
