---
type: story
importance: "Should have"
---

# Choose another Docker

As a person with a remote Docker, I want to point the window at another host, so that I manage containers where they run.

## Acceptance criteria

- The sidebar foot names the Docker in use (“Docker on This Mac”) and offers Choose Another Docker….
- An address is `unix:///…`, `tcp://…` or `ssh://…`; anything else says “The address is not one Docker can be reached at.” beside the field and keeps Connect unavailable.
- Connect with an empty address returns to this Mac.
- The chosen host is remembered between sessions.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Unreachable Docker is a state, not an error](../decisions/002-unreachable-docker-is-a-state.md)
