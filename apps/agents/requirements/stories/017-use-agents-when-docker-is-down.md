---
type: story
importance: "Must have"
---

# Use agents when Docker is not available

As a person using VOS, I want a clear answer when Docker is not running, and to keep using my other agents.

## Acceptance criteria

- A container form shows a note that Docker is not running and Save is unavailable.
- A chat with a container agent keeps its transcript readable and, in place of the composer, shows "Docker Isn’t Running" with a field for another Docker address and Try Again, so nothing can be sent while Docker is down.
- Try Again retries whether or not an address was typed.
- Remote and program agents chat and save as normal, and never mention Docker.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Docker matters only to container agents](../decisions/012-docker-matters-only-to-container-agents.md)
