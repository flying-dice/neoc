---
type: story
importance: "Must have"
---

# Start a chat

As a person using VOS, I want to start a conversation by choosing an agent, so that I can begin without any setup.

## Acceptance criteria

- Choosing an agent's row opens a blank chat with that agent, titled "New chat", with an invitation to write.
- Nothing is created, and the Chats list does not change, until the first message is sent.
- Opening another agent or chat discards the blank one without asking.
- The chat header shows which agent the chat is with and its kind.
- A long agent name does not make the composer taller: past 28 characters the placeholder says "Message the agent" (the strip above the chat names the agent); what the person types wraps as they type, up to five lines, then scrolls.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [A chat exists once its first message is sent](../decisions/003-a-chat-exists-once-its-first-message-is-sent.md)
- Decision: [The first line names the chat](../decisions/004-the-first-line-names-the-chat.md)
- Decision: [A tap starts a chat, an info button edits](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
