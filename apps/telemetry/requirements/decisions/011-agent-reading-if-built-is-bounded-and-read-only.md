---
type: decision
decided_on: 2026-11-30
---

# Agent reading, if built, is bounded and read-only

If agents get to read telemetry, they get three read-only operations that return summaries first and detail on request, with a limit on every list.

## Rationale

An agent diagnosing a failure needs the failed traces and their logs, not a dump of everything. Bounded summaries keep answers small. Read-only follows [Keep telemetry read-only](001-keep-telemetry-read-only.md).

## Related

- Story: [Read telemetry as an agent](../stories/017-read-telemetry-as-an-agent.md)
- Design: [Agent telemetry](../designs/001-agent-telemetry.md)
