---
type: decision
decided_on: 2026-11-30
---

# A tap starts a chat, an info button shows details

Tapping an agent's row starts a chat. The ⓘ button on the row shows the agent's details in a popover, and Edit Agent… is inside that popover and in a chat's menu.

## Rationale

The thing people do most with an agent is talk to it, so that gets the whole row. The styleguide's rule `LIST-08` says an info button only informs and never navigates, so the button opens a popover of details and editing is one step further, rather than the button opening the form directly (a first version did, and an independent review found it against the rule). Whether a tap should edit is an open question.

## Related

- Story: [Browse agents and chats](../stories/001-browse-agents-and-chats.md)
- Story: [Edit an agent](../stories/006-edit-an-agent.md)
- Story: [Start a chat](../stories/009-start-a-chat.md)
- Design: [Agents window](../designs/001-agents-window.md)
