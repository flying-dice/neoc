---
type: story
importance: "Must have"
---

# Browse agents and chats

As a person using VOS, I want to see my agents and my chats in one window, so that I can start or continue a conversation in one step.

## Acceptance criteria

- The sidebar, titled Agents, has one row per agent: its picture or its initials, its name, and a subtitle that is the address for a remote agent, "Container" for a container agent, or the command for a program agent.
- The last row of the agent rows is Add Agent….
- The ⓘ button on an agent's row shows the agent's details (type, address, image or command, work folder, number of chats) in a popover with Edit Agent…; it does not navigate.
- The open chat, or the agent of a blank chat, is highlighted in the sidebar as a tint pill.
- The Chats group lists chats newest used first, each with its title, its agent's name and the time since it was last used; at most the 200 newest are shown.
- A chat whose agent holds work in the background carries a mark saying so.
- With no chats, the Chats group reads "No Chats".
- With nothing open, the detail reads "No Chat Open": with agents it says to pick one in the sidebar; with none it says what kinds of agent can be added and offers Add Agent.
- From 700 points wide the sidebar and the chat sit side by side; below that one column shows at a time, and the chat has a back button named Agents.
- Each agent row is announced with its name, kind and subtitle, and each chat row with its title, agent and time.
- A name longer than its row is cut at the end with an ellipsis; an address, an image or a command in a subtitle is cut in the middle so its ending stays; a chat's title (48 characters at most) is cut at the end; nothing widens the page at any width down to 360.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Agents and chats, then the chat: two columns that collapse to a stack](../decisions/005-two-columns-that-collapse-to-a-stack.md)
- Decision: [A tap starts a chat, an info button edits](../decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
