---
type: story
importance: "Must have"
---

# Delete an app

As an operator, I want to delete an app and everything it owns, so that a probe, a mistake or a retired app leaves nothing behind and its name can be used again.

## Acceptance criteria

- `DELETE /api/apps/<app>` removes the app: it is no longer listed, answers 404 for its pages and API, and its name can be deployed again from nothing.
- Everything the app owned goes with it: revisions, grants and their history, secrets, logs, KV (the default namespace and the named ones), its SQL schema and login, queued messages and dead letters, cache entries, and its catalog source with the synced releases.
- It is refused with 409, naming the apps and resources, while another live app's allowlist contains an exact URI it is allowed to use, or a historical required binding references the app. Glob permissions never block deletion. `?force=true` deletes anyway, and subsequent access to the removed provider raises an error.
- Every node stops serving it and drops its VMs, previews and database connections.
- The command line (`neocloud apps rm <app> [--force]`), MCP (`delete_app`) and the console (an app's Overview, Delete app, confirmed by typing the app's name) do the same.

**Status today:** criteria 1, 2, 3, 4, 5 met (`test_038_delete_app.py`; the console's confirmation by the console's stories).

Evidence from the code: (2) the SQL drop runs first and the data's deletion second, in one transaction, so a failure leaves the app in place and the deletion can be repeated; the Valkey cache's keys (`nc:<app>:*`) are removed by its adapter; messages already in a Kafka topic are not recalled and, when read, find no app. (3) the check reads each other app's active bundle. (4) the deletion is announced like a deploy, and `refresh` (every 5 s) catches a missed announcement.

## Notes

There is no undelete and no trash: a deleted app's data is gone. Nothing records the deletion in an app's log, because the log goes with the app; the control API's caller is the record. Two app names that differ only by `-` against `_` share one SQL login (`nc_app_a_b`), so deleting one leaves the login to the other.

## Related

- Decision: [Delete an app and everything it owns](../decisions/038-delete-an-app-and-everything-it-owns.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Story: [Share resources and import them by URI](020-share-a-resource-and-bind-to-another-app-s.md)
- Story: [Manage one app in the console](032-manage-one-app-in-the-console.md)
