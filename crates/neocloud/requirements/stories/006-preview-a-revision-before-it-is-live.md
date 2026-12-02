---
type: story
importance: "Should have"
---

# Preview a revision before it is live

As an app developer, I want to open any stored revision at its own URL, so that I can check it without sending it traffic.

## Acceptance criteria

- `/apps/<app>@<revision>/` serves that revision while the live revision keeps serving `/apps/<app>/`.
- A preview of a revision that does not exist answers a clear not-found.
- Newer prereleases from the catalog appear as previews when auto-deploy is on.
- A held release is stored as a revision and can be previewed before it is accepted.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (1) also `<revision>.<app>.<domain>`; the revision is its full 16-digit id. (2) `the app has no such deployment`; an id that is not hexadecimal answers `no such app`.

## Notes

From the code:

- A preview runs against the app's own data: it shares the app's KV, SQL schema, queues, cache and secrets with the live revision. It is a way to check code, not an isolated copy.
- Any stored revision can be previewed, there is no expiry, and a preview's VMs are unloaded after the same idle time as any app. Revisions are never deleted.
- A deploy's answer carries its preview URL (`http://<revision>.<app>.<domain>/`).

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
- Decision: [Keep every revision, named by its content](../decisions/026-keep-every-revision-named-by-its-content.md)
