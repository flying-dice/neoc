---
type: story
importance: "Must have"
---

# Remove an agent

As a person using VOS, I want to remove an agent I no longer use, knowing what happens to my chats.

## Acceptance criteria

- Remove Agent is the last row of the edit form, in red, and asks for confirmation naming the agent.
- For a container agent the message says its chats, containers and volumes are deleted and the image stays.
- For a remote or program agent the message says its chats stay readable but cannot be continued.
- Cancel changes nothing.
- A chat whose agent was removed shows "Removed agent" as its agent, opens read-only (the transcript, and a sentence in place of the composer saying it cannot continue), and can still be deleted from its menu.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Removal says what it takes with it](../decisions/008-removal-says-what-it-takes-with-it.md)
