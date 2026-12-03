---
type: story
importance: "Must have"
---

# Browse todos

As a person using VOS, I want to see my todos gathered by smart list and by my own lists, with counts, so that I can see what needs doing without opening every list.

## Acceptance criteria

- The Lists column shows five smart lists as cards, each with its todo count: Today, Scheduled, All, Flagged and Completed.
- Today shows open todos due today or earlier. Scheduled shows open todos with a day, soonest first. All shows every open todo. Flagged shows open flagged todos. Completed shows done todos, most recently completed first.
- My Lists shows each list I made with its colour and the count of its open todos.
- Todos in one of my lists, in All and in Flagged appear in the order they were added; Today and Scheduled go by day, and todos on the same day keep that order.
- Rows in a smart list name the list each todo belongs to; rows in one of my lists do not.
- The window opens on Today. The open list and its card or row stay highlighted.
- A list with no todos says "No Todos" and, where I can add, "Type one below."; Completed says "Nothing has been completed yet."
- With no lists, the window says "Add a list to keep todos in." and offers no new-todo field.

## Related

- Design: [Todos window](../designs/002-todos-window.md)
- Decision: [Smart lists are fixed and computed](../decisions/002-smart-lists-are-fixed-and-computed.md)
- Decision: [Completed todos leave the open lists](../decisions/008-completed-todos-leave-open-lists.md)
