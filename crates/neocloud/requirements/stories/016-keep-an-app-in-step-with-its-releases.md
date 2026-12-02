---
type: story
importance: "Must have"
---

# Keep an app in step with its releases

As an operator, I want releases to be found by a webhook, a button or a poll, so that new versions appear without my watching.

## Acceptance criteria

- Each app has a webhook URL containing a secret; a request to it starts a fetch and nothing in the request is read or trusted.
- A burst of deliveries causes at most one fetch at once and one after the burst.
- Sync now fetches immediately.
- Every node polls each app every 60 seconds (configurable) and an app is synced by one node at a time; an unchanged repository costs no rate limit.
- A release is built once even with several nodes.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) answers 202; an unknown app and a wrong secret are the same 404. (2) fetches are at least 5 s apart. (4) `--source-poll-secs`: 60 by default, 10 at the least, 0 turns polling off; an unchanged repository answers 304 to the stored `ETag`. (5) a second attempt answers `release <tag> is already being built`.

## Notes

From the code: a sync reads the newest 30 releases, leaves drafts out, and records a failure on the app and in its log once when it starts or changes, and again once when it recovers.

## Related

- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
