---
type: story
importance: "Must have"
---

# Run an agent in a container

As a person using VOS, I want to run an agent from a Docker image, so that it works in a space of its own.

## Acceptance criteria

- The image can be picked from the images Docker has or typed; the command is required.
- The work folder starts as "/workspace" and must be absolute; a relative path is refused beside the field with one sentence and an example.
- Each chat with a container agent has its own container and volume.
- Environment, skills and MCP servers are set on the same form (stories 015 and 016).

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Pick the type first, and keep it](../decisions/002-pick-the-type-first-and-keep-it.md)
- Decision: [Docker matters only to container agents](../decisions/012-docker-matters-only-to-container-agents.md)
