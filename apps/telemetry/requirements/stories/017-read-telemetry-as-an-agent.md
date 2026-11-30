---
type: story
importance: "Could have"
---

# Read telemetry as an agent

As an agent, I want to list failed traces and read one with its logs, so that I can explain why a call failed without asking a person to copy it.

## Acceptance criteria

- An agent can list traces, filtered to failed ones or to an app, newest first, with a limit.
- An agent can read one trace with its steps and logs.
- An agent can list logs by level, layer, app, text or trace.
- Every operation is read-only and bounded.

## Related

- Design: [Agent telemetry](../designs/001-agent-telemetry.md)
- Decision: [Agent reading, if built, is bounded and read-only](../decisions/011-agent-reading-if-built-is-bounded-and-read-only.md)
- Decision: [Keep telemetry read-only](../decisions/001-keep-telemetry-read-only.md)
