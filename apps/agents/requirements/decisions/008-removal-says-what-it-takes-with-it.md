---
type: decision
decided_on: 2026-11-30
---

# Removal says what it takes with it

The Remove and Delete confirmations say what goes with the thing: a container agent takes its chats, containers and volumes and leaves the image; a remote or program agent leaves its chats readable; deleting a container agent's chat removes its container and data; work in the background is asked about separately.

## Rationale

The consequences differ by kind and none can be undone. Saying so, in the confirmation, is cheaper than a person finding out afterwards.

## Related

- Story: [Remove an agent](../stories/007-remove-an-agent.md)
- Story: [Delete a chat](../stories/014-delete-a-chat.md)
- Design: [Agents window](../designs/001-agents-window.md)
