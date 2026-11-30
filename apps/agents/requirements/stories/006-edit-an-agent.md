---
type: story
importance: "Must have"
---

# Edit an agent

As a person using VOS, I want to change an agent's details later, so that I do not have to remove it and start again.

## Acceptance criteria

- Edit Agent… in the popover of an agent row's ⓘ button, and in a chat's menu, both open the form with the agent's current values.
- The form shows only the fields of the agent's own type, and the type cannot be changed.
- Saving updates the agent in place; its chats stay in the list.
- A change applies to a chat the next time that chat connects, not to a connection already open.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Pick the type first, and keep it](../decisions/002-pick-the-type-first-and-keep-it.md)
- Decision: [A tap starts a chat, an info button edits](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)
