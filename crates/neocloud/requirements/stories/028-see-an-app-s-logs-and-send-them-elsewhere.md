---
type: story
importance: "Should have"
---

# See an app's logs and send them elsewhere

As an operator, I want per-app logs and telemetry adapters, so that I can find failures and forward them to my own systems.

## Acceptance criteria

- `neocloud logs <app> -f` streams that app's logs; the console shows them live.
- Deploys, rollbacks, dead letters, failed cron runs and each catalog step are logged for the app.
- A telemetry adapter written in Luau can be installed and receives batches; a failing adapter does not stop logging.
- Secret values are never logged.
- Logs are kept for 7 days and can be filtered by level.
- A log line is cut at 8,192 bytes; delivery is best-effort and is never on a request's path.

**Status today:** criteria 1, 2, 3, 5, 6 met; criterion 4 partly met (the platform never writes one, but an app can print what it reads).

Evidence from the code: (1) the command prints the newest 200 lines, then follows every 0.7 s; the console reads every 1.2 s and keeps 2,000 lines. (2) also loads, grants and revokes. (3) a failed batch is logged on the node and dropped. (5) the 7 days are fixed, not a setting; the level filter matches one level exactly. (6) a record is dropped if the writer is far behind.

## Notes

From the code: a record has the app, the revision, the node, a level (`info`, `warn`, `error` or what `@neoc/log` writes), a time and a message. `print` writes at `info`. Records are written in batches of up to 500 every 250 ms. Installing and running telemetry adapters is its own story: [Install a telemetry adapter](036-install-a-telemetry-adapter.md).

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Deliver logs best-effort and keep them for a week](../decisions/031-deliver-logs-best-effort-and-keep-them-for-a-week.md)
