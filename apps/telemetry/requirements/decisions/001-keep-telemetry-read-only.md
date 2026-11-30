---
type: decision
decided_on: 2026-11-30
---

# Keep telemetry read-only

People and agents can read what was recorded. Nobody can edit, delete or clear it from Telemetry.

## Rationale

A record that can be removed or rewritten by the person looking at it, or by an agent that is being investigated, stops being evidence of what happened. The host already keeps it only briefly (see [Telemetry is kept in memory on the host](003-telemetry-is-kept-in-memory-on-the-host.md)), so a clear button would add risk and little value.

## Related

- Story: [Clear recorded telemetry](../stories/019-clear-recorded-telemetry.md)
- Story: [Read telemetry as an agent](../stories/017-read-telemetry-as-an-agent.md)
- Design: [Agent telemetry](../designs/001-agent-telemetry.md)
