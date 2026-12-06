---
type: story
importance: "Must have"
---

# Use my own SQL database

As an app developer, I want a schema and a login of my own, so that I can use real SQL without touching anyone else's data.

## Acceptance criteria

- `query`, `exec` and `batch` (one transaction) run against the app's own schema.
- The app's login cannot read or write the platform's tables, another app's schema or any role; a statement trying to is refused.
- Rows come back as one handle; Postgres can build the whole response document.
- The SQL runner in the console and the MCP `sql` tool run as that app.
- A statement is stopped after 10 seconds.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (2) checked by `spec/neocloud/test_022_sql.py`, including `RESET ROLE` inside a batch.

## Notes

See [Run each app's SQL as its own login](../decisions/017-run-each-apps-sql-as-its-own-login.md).

From the code: the app's login and schema are named `nc_app_<app>` (hyphens as underscores), made on first use; a named database an app owns is `nc_app_<owner>.<name>`. Each app holds at most 4 connections per node, closed after 30 s idle. The API and MCP choose rows or a row count by the statement's first word unless told (`rows`).

See [Run each app's SQL as its own login](../decisions/017-run-each-apps-sql-as-its-own-login.md).

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
