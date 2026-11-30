---
type: decision
decided_on: 2026-11-30
---

# Consecutive tool calls collapse into one row

Consecutive tool calls collapse into one quiet row that says how many. Plans, file changes, thoughts and permission requests keep their own rows.

## Rationale

A busy agent can make dozens of tool calls in a row, which would bury what it said. The person cares about the sentence, the changed files and the questions; the tool log is detail on request.

## Related

- Story: [Send a message and follow the reply](../stories/010-send-a-message-and-follow-the-reply.md)
- Design: [Agents window](../designs/001-agents-window.md)
