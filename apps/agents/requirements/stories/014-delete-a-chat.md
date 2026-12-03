---
type: story
importance: "Must have"
---

# Delete a chat

As a person using VOS, I want to delete a chat, knowing what goes with it.

## Acceptance criteria

- Delete Chat is in the chat's menu, in red and last, and asks "Delete this chat?".
- For a container agent the message says the container and the data the chat used are removed too.
- If the agent holds work in the background, confirming asks a second question, "Stop the work in the background?", before anything is deleted.
- Cancel at either question changes nothing.
- After deleting, the chat is gone from the list and the window returns to the sidebar at narrow widths.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Removal says what it takes with it](../decisions/008-removal-says-what-it-takes-with-it.md)
