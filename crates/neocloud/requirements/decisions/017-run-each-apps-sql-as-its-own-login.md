---
type: decision
decided_on: 2026-12-02
---

# Run each app's SQL as its own database login

Each app's SQL runs as a login of its own with its own schema, no role memberships and no rights on platform tables. A critical flaw found in review let SQL escape to platform privileges; this closes it.

## Rationale

A bug or hostile statement in one app cannot read another app's data or the platform's.

## Related

- Story: [Use my own SQL database](../stories/022-use-my-own-sql-database.md)
- Story: [Share a resource and bind to another app's](../stories/020-share-a-resource-and-bind-to-another-app-s.md)
