---
type: story
importance: "Should have"
---

# Come back to a chat

As a person using VOS, I want to return to a chat later and find it as I left it, so that long work is not lost.

## Acceptance criteria

- A chat opens with its newest items in view; scrolling up offers "Show Earlier Messages" to load older ones.
- An item too long to show fully is cut and can be read whole on request.
- A chat keeps its own agent session and reconnects after the app restarts.
- If the agent cannot reload the session, a fresh one starts and a note says "This chat started afresh: the agent couldn’t reload the earlier conversation."
- A connection that has been idle closes, except while the agent holds work in the background.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [A chat exists once its first message is sent](../decisions/003-a-chat-exists-once-its-first-message-is-sent.md)
