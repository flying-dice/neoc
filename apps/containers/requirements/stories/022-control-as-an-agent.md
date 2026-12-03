---
type: story
importance: "Must have"
---

# Start, stop and restart as an agent

As an agent asked to restart a service, I want to start, stop or restart a container, and start or stop a stack, so that I can recover a service without a person.

## Acceptance criteria

- `start_container`, `stop_container` and `restart_container` take a container name; `stop_container` waits 10 seconds before Docker stops it forcibly.
- `start_stack` brings the stack up in dependency order and `stop_stack` takes it down in the reverse order.
- A container or stack that does not exist fails with a sentence saying so; a refusal from Docker is passed on in Docker’s words.
- An open window shows the change without a refresh.
- No operation creates, edits, removes, prunes, pulls or builds anything.

## Related

- Design: [Agent containers](../designs/001-agent-containers.md)
- Decision: [Agents get a safe slice: observe, read logs, start, stop and restart](../decisions/001-agents-get-a-safe-slice.md)
