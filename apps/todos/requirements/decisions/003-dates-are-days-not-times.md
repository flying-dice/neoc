---
type: decision
decided_on: 2026-11-30
---

# Dates are days, not times

A due date is a calendar day (`YYYY-MM-DD`), with no time of day. "Today" is the person's own day, worked out in the window; the agent operations take and return days and have no idea of today. A day that does not exist, such as 2026-02-31, is refused everywhere.

## Rationale

Todos here are things to do on a day, not alarms. A day needs no time zone arithmetic for agents, and refusing impossible days stops a todo that can never be due.

## Related

- Story: [Set notes, a due day and a flag](../stories/005-set-notes-due-and-flag.md)
- Story: [Add a todo as an agent](../stories/012-add-a-todo-as-an-agent.md)
- Design: [Todos window](../designs/002-todos-window.md)
