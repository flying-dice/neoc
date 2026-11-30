---
type: story
importance: "Must have"
---

# Recover when Docker is unreachable

As a person whose Docker is not running, I want to be told so plainly and recover, so that I am not left with an empty window.

## Acceptance criteria

- When Docker cannot be reached the window shows one screen: what is wrong, an address field and Connect.
- The reason is Docker’s own, in plain words; it is not shown as an error banner.
- An empty address means the Docker on this Mac.
- Every action that needs Docker is refused with the same reason while it is unreachable.
- When Docker comes back the window returns to where the person was without a manual refresh.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Unreachable Docker is a state, not an error](../decisions/002-unreachable-docker-is-a-state.md)
