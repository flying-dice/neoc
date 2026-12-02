---
type: story
importance: "Must have"
---

# Share a resource and bind to another app's

As an app developer, I want to own named KV namespaces, queues and SQL databases and share them, so that apps can cooperate without sharing code.

## Acceptance criteria

- A resource is private until its owner sets `share` to `*` or to a list of apps.
- `access: read` lets others read only; a read-only SQL binding fails any write, including one hidden in a query.
- A queue binding can send; only the owner consumes.
- A binder's deploy is refused, with the reason, when the owner does not share it, has no such resource or is not deployed; `optional: true` deploys anyway and use then fails with the reason.
- An owner's deploy reloads its binders, so a removed share stops working within 1 second and the binder's other bindings keep working.
- The Overview shows what an app owns, who each is shared with, and what it binds.
- Only KV namespaces, queues and SQL databases can be shared; the cache cannot.

**Status today:** criteria 1, 2, 3, 4, 5, 6, 7 met.

Evidence from the code: (2) writes fail with a read-only error; Postgres refuses the hidden write. (6) the cards appear when the app owns or binds anything.

## Notes

See [Let owners opt in to sharing](../decisions/010-let-owners-opt-in-to-sharing.md).

From the code: resource, queue and secret names are letters, digits, `-` and `_` (48 at most); two SQL names that differ only by `-` against `_` are the same database to Postgres and are refused. A share is revoked only by the owner deploying a manifest without it ([Open Questions](../index.md#contradictions-between-decisions-readme-and-code)).

See [Let owners opt in to sharing](../decisions/010-let-owners-opt-in-to-sharing.md).

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
