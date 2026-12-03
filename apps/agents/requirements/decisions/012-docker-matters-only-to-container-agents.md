---
type: decision
decided_on: 2026-11-30
---

# Docker matters only to container agents

Only container agents depend on Docker. When it is down, container forms and chats say so and offer another Docker address; remote and program agents are unaffected and never mention Docker.

## Rationale

A failure should stay with what it affects. Someone whose only Docker is down can still talk to a remote agent.

## Related

- Story: [Use agents when Docker is not available](../stories/017-use-agents-when-docker-is-down.md)
- Story: [Run an agent in a container](../stories/004-run-an-agent-in-a-container.md)
- Design: [Agents window](../designs/001-agents-window.md)
