---
type: decision
decided_on: 2026-12-12
---

# Put apps in namespaces by a qualified name

Taken for [story 045](../stories/045-run-the-same-apps-in-separate-namespaces.md). The owner asked for production and development copies of the same apps on one node, with development deployed directly and kept apart from production's data and deployments. The owner can overrule any point.

1. **One identity string, typed at the edges.** Inside the node, an app in a namespace is the single name `<namespace>~<app>`. `~` cannot appear in an app name, so the mapping cannot collide, and a bare name is the default namespace. Storage, cross-node announcements, pools, the bundle cache, Valkey keys, Kafka keys and quoted SQL identifiers take the qualified name unchanged. No table gains a column and no data moves ([decision 035](035-owe-no-migration-before-the-first-release.md) would allow one, but none is needed). `neocloud_domain::app::AppId` parses and formats it, and every place that validated a bare app name validates an `AppId` instead.
2. **Namespaces are chosen at the edges and never by the app.** The control API, MCP and the command line take the qualified name. A namespace's own listener serves that namespace's apps by their bare names, so the absolute paths apps already write (`/apps/todos/`) and host names keep working inside it. A per-namespace listener was chosen over a path prefix such as `/ns/dev/apps/…` because a prefix would send those absolute paths to the default namespace. A deploy answers with a `preview` that reaches the qualified revision: the revision's host name under the app domain with the port the namespace's listener is bound to (`http://<revision>.<app>.<domain>:<port>/`, the default namespace's form plus that port, never the bind address, which may be a wildcard or port 0), otherwise a path on the main listener, `/apps/<namespace>~<app>@<revision>/`, because a host name holds only a bare name. A listener may be given a public URL (`<namespace>=<address>=<url>`), which then names its previews and the console's links; without one, the console opens a namespaced app over plain HTTP on the host it was loaded from at the listener's port. Browsers share cookies across ports, so a namespace that must not share sessions with the main listener needs a public URL with a host name of its own. Every listener drains its requests on shutdown.
3. **What an app writes is relative to its namespace.** Resource URI owners, share lists, exports' shares and allowlist patterns in a manifest or in code are bare names. They are qualified with the app's own namespace before any lookup, and a share is checked between two apps of the same namespace only. In this version, no form reaches another namespace, so `"*"` cannot cross one.
4. **An app cannot tell it is in a namespace.** Namespaces are NeoCloud's concern alone: `neocloud:node.app()`, the URIs an app reads back and the errors it is shown use the bare name, and no module says which namespace an app runs in, so the same code behaves the same in every namespace. An earlier draft offered `neocloud:node.namespace()`; it was removed before release because an app that can branch on its namespace is no longer the same app in each. Postgres's own catalog (`current_user`, `current_schema()`) still names the app's qualified role, because that role is what keeps the data apart; an app sees it only by asking Postgres.
5. **Postgres limits are checked at deploy.** The SQL role is `nc_app_` plus the qualified name with `-` mapped to `_` (still injective: neither `_` nor `~` is allowed in a bare name, and `~` is kept as is inside the quoted identifier). Deploy refuses a name whose role, or the role of a declared named database, would exceed 63 bytes. Before this decision, the check happened only at the first SQL call.
6. **Deleting a namespace's app touches only that app.** The prefix sweeps (`starts_with(app, '<app>.')`, Valkey `nc:<app>:*` and `nc:<app>.*`) already match exactly one qualified name. Deleting a whole namespace is not offered yet; delete its apps.

## Not done

Cross-namespace sharing, a namespace-wide delete, and per-namespace operator tokens are out of scope. Host names of the form `<app>.<namespace>.<domain>` on the main listener are not offered, because they clash with `<revision>.<app>.<domain>`; use the namespace's listener.

## Related

- Story: [Run the same apps in separate namespaces](../stories/045-run-the-same-apps-in-separate-namespaces.md)
- Decision: [Owe no migration before the first release](035-owe-no-migration-before-the-first-release.md)
