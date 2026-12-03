---
type: story
importance: "Must have"
---

# Manage a stack

As a person running a Compose stack, I want to start, stop, restart or remove the whole stack, so that I act on the project as one thing.

## Acceptance criteria

- A stack view shows Start, Stop, Restart and Remove above its containers.
- Start brings containers up in dependency order; Stop takes them down in the reverse order.
- Remove asks “Remove “<stack>”?” and says it removes the containers and the network and keeps the volumes.
- After a confirmed Remove the stack leaves the sidebar and the list returns to All Containers.
- Dependency order comes from the stack’s own declared dependencies; containers with none start in name order.
- A failure part-way names the container Docker refused, shows Docker’s words, stops there, and leaves the rest as it was.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Destructive actions ask once](../decisions/004-confirm-destructive-actions-once.md)
