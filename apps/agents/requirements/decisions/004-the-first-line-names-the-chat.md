---
type: decision
decided_on: 2026-11-30
---

# The first line names the chat

A chat is titled with the first line of its first message, clipped to 48 characters, and "New chat" if that message has no text. The title is not changed by later messages.

## Rationale

The person already wrote a good label, and nothing needs to be generated or waited for. Clipping keeps rows to one line. Renaming is a Could-have, not part of this decision.

## Related

- Story: [Start a chat](../stories/009-start-a-chat.md)
- Story: [Send a message and follow the reply](../stories/010-send-a-message-and-follow-the-reply.md)
- Story: [Organise chats](../stories/019-organise-chats.md)
- Design: [Agents window](../designs/001-agents-window.md)
