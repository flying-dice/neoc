---
type: story
importance: "Must have"
---

# List services as an agent

As an agent helping a person, I want to list the machine's services and their state, so that I can answer questions about what is running.

## Acceptance criteria

- `list_services` returns the service manager's kind and each service's label, description, state, whether it starts automatically and its program.
- An optional `state` narrows the list to one state.
- A machine with no usable service manager answers with no manager, an empty list and the manager's own sentence, as the window does.
- The agent cannot start, stop, restart, configure, register or unregister anything.

## Related

- Design: [Agent services](../designs/001-agent-services.md)
- Decision: [Keep agent access read-only](../decisions/001-keep-agent-access-read-only.md)
