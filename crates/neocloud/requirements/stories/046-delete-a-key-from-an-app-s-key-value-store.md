---
type: story
importance: "Must have"
---

# Delete a key from an app's key-value store

As an operator of a NeoCloud node (a person, or an agent using the operator MCP), I want to delete a key from an app's key-value store as well as read it, so that I can remove stale data, such as a registry entry for an app that no longer exists, without deploying code just to do it.

## Acceptance criteria

- Given an operator with a valid token, when they delete a key in an app's namespace (`DELETE /api/apps/<app>/kv/<key>[?namespace=<ns>]`), then the key is gone (204) and later reads no longer list it.
- Given a key that does not exist, when it is deleted, then the answer says so (404, `no such key`) and nothing else changes.
- Given a caller without a valid token, when they try to delete a key, then they are refused (401) and the key remains.
- Given a namespace shared with other apps (such as `kv://apps/registry`), when the operator deletes a key from it (`?namespace=registry` on the owning app), then it works the same as for the app's own namespace.
- The operator MCP offers `kv_delete` beside `kv_list`, both taking an optional `namespace`, so an agent can modify as well as read.

**Status today:** criteria 1, 2, 3, 4, 5 met (`features/046-delete-a-key-from-an-app-s-key-value-store.feature`; the MCP tool also in `spec/neocloud/test_030_mcp.luau`).

Evidence from the code: one operation, `ops::kv_delete`, behind both the REST route and the MCP tool, on the same `KvPort::delete` an app's `kv.delete` uses. The key is one path segment, percent-decoded, so a key holding `/` is sent as `%2F`. A namespace is addressed by its owning app and its name, as `GET /api/apps/<app>/kv?namespace=` reads it; an app in a namespace is `<namespace>~<app>`.

## Notes

The console's Key-value page stays read-only ([story 032](032-manage-one-app-in-the-console.md)); a Delete there is a follow-up. An expired key the sweeper has not yet removed is still a row, so deleting it answers 204.

## Related

- Story: [Store values by key](021-store-values-by-key.md)
- Story: [Operate NeoCloud as an agent](030-operate-neocloud-as-an-agent.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Issue: flying-dice/nc/neoc#128
