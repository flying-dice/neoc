---
type: design
---

# Agent telemetry

## API proposal

A proposal for what agents could use to read telemetry. **Nothing here exists for agents today**: the only operation an agent can reach is a private demonstration (`_probe`), and there is no agent-facing way to list or read traces or logs. This page exists so the product owner can decide whether to build it ([story 017](../stories/017-read-telemetry-as-an-agent.md), Could have). Everything below is a proposal.

Three public operations, all read-only and bounded ([Agent reading, if built, is bounded and read-only](../decisions/011-agent-reading-if-built-is-bounded-and-read-only.md), [Keep telemetry read-only](../decisions/001-keep-telemetry-read-only.md)).

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `TraceSummary` | public | `trace: string` (32 hex characters), `call: string` (the root call name), `app: string`, `started: string` (ISO 8601), `durationMs: number`, `spanCount: number`, `failed: number` (spans that failed) |
| `Span` | public | `id: string`, `parent: string \| null`, `name: string`, `layer: "page" \| "host" \| "backend"`, `app: string`, `startMs: number` (offset from the trace start), `durationMs: number`, `status: "ok" \| "error" \| "unset"`, `attributes: { [name: string]: string }`, `depth: number` |
| `Trace` | public | a `TraceSummary` plus `spans: Span[]` in timeline order (parents before children, siblings by start) and `logs: LogEntry[]` oldest first |
| `LogEntry` | public | `time: string` (ISO 8601 with milliseconds), `severity: "trace" \| "debug" \| "info" \| "warn" \| "error"`, `message: string`, `layer`, `app: string`, `trace: string \| null`, `span: string \| null`, `attributes: { [name: string]: string }` |
| `ProbeResult` | private | `units: number` |

Logs have no identifier today. A log is identified by its time, trace and message, which is enough to read but not to link, and the window's own selection of a log depends on a stable one; see the open question on the [index](../index.md). The window's Copy Details writes the same field names, lowercase layers and ISO 8601 times as this proposal.

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_traces` | public | `{ failed?: boolean, app?: string, query?: string, limit?: number }` (limit default 20, at most 100) | `{ traces: TraceSummary[], total: number, truncated: boolean }`, newest first; `total` counts every match | no |
| `get_trace` | public | `{ trace: string }` | `Trace` | no |
| `list_logs` | public | `{ minLevel?: severity (default "info"), layer?: layer, app?: string, query?: string, trace?: string, limit?: number }` (limit default 50, at most 300) | `{ logs: LogEntry[], total: number, truncated: boolean }`, newest first | no |
| `_probe` | private | `{ fail?: boolean }` | `ProbeResult` (`{ units: 3 }`); writes a log and a span; when `fail` is true it logs an error and raises "the probe failed on purpose" | writes telemetry only |

`_probe` is a demonstration for the Try It area and stays private.

### Events

None proposed. Agents ask; telemetry does not push.

### Examples (proposals)

```json
// list_traces { "failed": true, "limit": 5 }
{ "traces": [ { "trace": "2ceaee21bf46bc00aa80754d1a1a8d4f", "call": "rpc add_keychain_item", "app": "keychain",
                "started": "2026-11-30T14:05:26.000Z", "durationMs": 236, "spanCount": 5, "failed": 3 } ], "total": 2, "truncated": false }

// get_trace { "trace": "2ceaee21bf46bc00aa80754d1a1a8d4f" }  (abridged)
{ "trace": "2ceaee21…", "call": "rpc add_keychain_item", "failed": 3,
  "spans": [ { "name": "rpc add_keychain_item", "layer": "page", "depth": 0, "startMs": 0, "durationMs": 236, "status": "error", "attributes": { "error": "the vault is locked" } } ],
  "logs":  [ { "severity": "error", "message": "Could not add the item: the vault is locked", "layer": "backend", "app": "keychain" } ] }

// list_logs { "minLevel": "error", "limit": 3 }
{ "logs": [ { "time": "2026-11-30T14:05:26.216Z", "severity": "error", "message": "Could not add the item: the vault is locked", "trace": "2ceaee21…", "span": "c66e192f" } ], "total": 3, "truncated": false }

// get_trace { "trace": "0000" }  -> error
"There is no trace 0000. The host keeps traces in memory only, so it may have restarted."
```

### Edge cases

- Lists are bounded: a larger `limit` than the maximum is reduced to it, and `truncated: true` with the `total` says so.
- A trace the host no longer keeps returns a plain sentence, not a code, as with the other agent operations.
- A log written outside any call has `trace: null` and `span: null`.
- Attribute values are returned as stored. Whether values need masking is an open question on the [index](../index.md).
- If telemetry cannot be read, the operation fails with "Telemetry is unavailable." and changes nothing.

### Rationale

An agent investigating a failure needs the failed traces first, then one trace with its logs. `list_traces` with `failed: true` answers the first, `get_trace` the second, and `list_logs` covers lines that belong to no call. Summaries keep the first answer small. The shapes match what the window shows, so a person and an agent describe the same failure in the same words ([Telemetry window](002-telemetry-window.md)).

## Related

- Story: [Read telemetry as an agent](../stories/017-read-telemetry-as-an-agent.md)
- Decision: [Keep telemetry read-only](../decisions/001-keep-telemetry-read-only.md)
- Decision: [Agent reading, if built, is bounded and read-only](../decisions/011-agent-reading-if-built-is-bounded-and-read-only.md)
