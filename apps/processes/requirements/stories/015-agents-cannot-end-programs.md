---
type: story
importance: "Won't have"
---

# Agents do not see or end processes

This is a constraint the product keeps, not a feature to build, so it is marked Won't have.

As an owner of this machine, I want agents to have no way to list or end its processes, so that no agent can stop a program unattended.

## Acceptance criteria

- No agent operation lists, inspects or ends processes.
- The person's own operations in this window are not offered to agents.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Give agents no access to processes](../decisions/001-no-agent-access-to-processes.md)
