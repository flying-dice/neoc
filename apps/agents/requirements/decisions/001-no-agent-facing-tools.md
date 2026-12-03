---
type: decision
decided_on: 2026-11-30
---

# Agents has no agent-facing tools

The app gives agents no tools of its own. Chats are for people. The tools agents use come from the other apps running in VOS, offered through the host's MCP endpoint, not from Agents.

## Rationale

Starting, reading and deleting chats, and registering agents, would let one agent steer another or reach someone's stored conversations and secrets. Nothing in the people's stories needs an agent to do these things. This is the honest finding of the review of the product's surface, not a gap to fill, and no API proposal is written.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
