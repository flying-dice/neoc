---
type: story
importance: "Must have"
jira: NEOC-582
---

# Share resources and import them by URI

As an application developer, I want location-independent resource URIs and an explicit allowlist so that apps can import resources without coordinating local names or knowing every provider in advance.

## Acceptance criteria

- KV namespaces, SQL databases, queues and exported functions have canonical URIs using `kv://`, `sql://`, `queue://` and `ipc://`. The address contains the app name and one resource name. An app can address its own implicit KV, SQL and queues.
- A consumer declares concrete URIs or glob patterns in `resource_allowlist`. Its `require` takes a concrete URI and returns the appropriate resource handle or a callable function.
- Cross-app access requires a matching consumer allowlist entry and the provider's `share` permission. A resource is private unless the provider shares it with all apps or a list of named apps.
- Access honors the provider's restrictions. A read-only KV or SQL share refuses writes, including writes through SQL queries. A queue import can send messages to the provider, which owns consumption.
- Allowlist patterns work when a provider deploys later, with no consumer deploy. Removing a declaration or revoking sharing prevents subsequent operations on that URI, including through retained handles and imported functions. Other imports keep working. A revision whose initialization needed a missing provider can recover when it deploys.
- A provider declares individual functions in `exports` and returns those functions at the root of its entry module. An authorized consumer calls a function imported from `ipc://<app>/<function>` directly. Calls cross app boundaries with JSON values and preserve multiple return values.
- NeoCloud accepts URI allowlists in new deployments. It rejects named bindings with migration guidance. Stored revisions keep their historical format and can still serve or roll back.
- Overview shows the provider's resources and exported functions with their sharing policy, and the consumer's allowlist.
- Resource resolution and function invocation are platform facilities. Discovery of tools, registration of capabilities and agent conventions belong to applications.

**Status today:** criteria 1–9 are met. The executable specification covers URI imports, provider sharing, persistent handles, late providers on a second node, direct IPC, rollback of a stored binding revision and Overview. [NEOC-582](https://flying-dice.atlassian.net/browse/NEOC-582)

## Related

- [The app manifest](../designs/001-manifest.md)
- [Let owners opt in to sharing](../decisions/010-let-owners-opt-in-to-sharing.md)
- [Delete an app](038-delete-an-app.md)
