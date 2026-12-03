---
type: decision
decided_on: 2026-11-30
---

# Unreachable Docker is a state, not an error

When Docker cannot be reached the window shows one dedicated screen with the reason and an address field, not an error banner over empty lists. An empty address means the Docker on this Mac.

## Rationale

A person whose Docker is not running has nothing to fix in the window except the address. An empty window with a red banner invites hunting. One plain screen says what is wrong and offers the one thing that can help; and the window comes back by itself when Docker does.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Recover when Docker is unreachable](../stories/017-docker-unreachable.md)
- Story: [Choose another Docker](../stories/018-choose-another-docker.md)
