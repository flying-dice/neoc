# Requiring a resource from another app

A resource URI names a provider app and something it shares. Use `kv://` or `sql://` for storage, `queue://` to send to a queue, and `ipc://` for an exported function. A dotted name such as `require("format.slug")` still loads a Luau file from your own bundle.

For example, the **directory** app can publish a named KV resource read-only to **notes**. Put this fragment in the provider’s `neocloud.json`:

```json
{ "resources": { "kv": { "contacts": { "share": ["notes"], "access": "read" } } } }
```

In the consumer’s `neocloud.json`, admit the exact address:

```json
{ "resource_allowlist": ["kv://directory/contacts"] }
```

The consumer can now call `require("kv://directory/contacts"):get("support")`. App names in URIs, shares and patterns are bare and mean apps of the caller's own [namespace](../namespaces/neocloud.md). The allowlist can use globs, but the string passed to `require` names one concrete resource. A provider can revoke sharing by deploying a changed manifest. Subsequent uses of a handle already held by the consumer recheck the provider’s active share. For IPC, the exported function runs in the provider’s sandbox.

[Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [Manifest and sharing rules](../../crates/neocloud/requirements/designs/001-manifest.md)
