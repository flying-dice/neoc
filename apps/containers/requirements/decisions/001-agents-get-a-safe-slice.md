---
type: decision
decided_on: 2026-11-30
---

# Agents get a safe slice: observe, read logs, start, stop and restart

Agents can list containers, images, volumes and networks, read logs, and start, stop and restart containers and start or stop stacks. Creating, editing, removing, pruning, pulling, building and recipes are for the person only.

## Rationale

An agent acts quickly and at a distance from the person. Observing is harmless, and start, stop and restart can be undone for a service and are what recovering a service needs (a one-shot job that was stopped does lose its work, so the person should know agents can do this). Removing a container or a volume, or pulling and building, cannot be undone or spends the person’s disk, network and trust, so a person makes those choices with the whole window in front of them. Restarting a whole stack is left out for now (see the open question).

## Related

- Design: [Agent containers](../designs/001-agent-containers.md)
- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Observe as an agent](../stories/021-observe-as-an-agent.md)
- Story: [Start, stop and restart as an agent](../stories/022-control-as-an-agent.md)
- Story: [Restart a stack as an agent](../stories/024-agents-restart-a-stack.md)
