---
type: decision
decided_on: 2026-11-30
---

# Pick the type first, and keep it

A person chooses Remote, Container or Program before anything else, the form then shows only that type's fields, and the type cannot be changed afterwards.

## Rationale

The three types need different things (an address, an image, a command), and a form that asked for all of them would be mostly empty. A type change would have to decide what to do with a container's chats and volumes, or a keychain token, so a person who chose wrongly adds the agent again. Whether to allow the change is an open question in the index.

## Related

- Story: [Add an agent: choose the type first](../stories/002-add-an-agent.md)
- Story: [Connect a remote agent](../stories/003-connect-a-remote-agent.md)
- Story: [Run an agent in a container](../stories/004-run-an-agent-in-a-container.md)
- Story: [Run a program on this machine](../stories/005-run-a-program-on-this-machine.md)
- Story: [Edit an agent](../stories/006-edit-an-agent.md)
- Design: [Agents window](../designs/001-agents-window.md)
