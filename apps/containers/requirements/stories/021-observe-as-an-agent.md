---
type: story
importance: "Must have"
---

# Observe as an agent

As an agent working with the person’s containers, I want to list containers, images, volumes and networks and read logs, so that I can answer questions about the system.

## Acceptance criteria

- `list_containers` returns the Docker version and each container’s name, image, state, status, ports and stack, optionally for one stack.
- `container_logs` returns text and a truncated flag; lines is 1 to 2000, default 200.
- `list_images`, `list_volumes` and `list_networks` return their lists.
- All five are read-only.
- When Docker is unreachable each fails with Docker’s reason in one sentence.

## Related

- Design: [Agent containers](../designs/001-agent-containers.md)
- Decision: [Agents get a safe slice: observe, read logs, start, stop and restart](../decisions/001-agents-get-a-safe-slice.md)
