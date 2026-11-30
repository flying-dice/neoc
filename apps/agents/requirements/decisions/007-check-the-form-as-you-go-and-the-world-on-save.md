---
type: decision
decided_on: 2026-11-30
---

# Check the form as you go, and the world on Save

The form checks what it can as the person types (format, limits, duplicates) and shows one sentence under the field; what only the machine or network can answer (does this folder exist) is checked when Save is pressed and shown the same way.

## Rationale

Waiting for Save to say that an address is missing its host wastes a round trip, while a folder's existence cannot be known earlier without asking. Both end up in the same place so the person looks in one place.

## Related

- Story: [Add an agent: choose the type first](../stories/002-add-an-agent.md)
- Story: [Connect a remote agent](../stories/003-connect-a-remote-agent.md)
- Story: [Run a program on this machine](../stories/005-run-a-program-on-this-machine.md)
- Story: [Give an agent environment and MCP servers](../stories/015-give-an-agent-secrets-and-tools.md)
- Story: [Recover from a failure](../stories/018-recover-from-a-failure.md)
- Design: [Agents window](../designs/001-agents-window.md)
