---
type: decision
decided_on: 2026-11-30
---

# Names and settings outlive the server

The app is the only copy of the names, the port, the upstream servers and the logging choice. Turning the server off removes its container but keeps all of these, and so does a refusal from Docker.

## Rationale

The person's work is the names; the container is a throwaway that can be made again from them. Off should mean paused, not erased.

## Related

- Story: [Turn the server on and off](../stories/002-turn-the-server-on-and-off.md)
- Story: [Recover when the server is not answering](../stories/006-recover-when-the-server-is-not-answering.md)
- Design: [DNS window](../designs/002-dns-window.md)
