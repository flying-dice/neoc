---
type: story
importance: "Could have"
---

# Restart a stack as an agent

As an agent recovering a stack, I want to restart a whole stack in one call, so that I do not stop and start it myself.

## Acceptance criteria

- A `restart_stack` operation stops then starts a stack in the same orders as `stop_stack` and `start_stack`.
- It fails and reports Docker’s words on the first refusal.
- It never removes anything.

## Related

- Design: [Agent containers](../designs/001-agent-containers.md)
- Decision: [Agents get a safe slice: observe, read logs, start, stop and restart](../decisions/001-agents-get-a-safe-slice.md)
