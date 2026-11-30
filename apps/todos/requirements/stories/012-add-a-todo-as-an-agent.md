---
type: story
importance: "Must have"
---

# Add a todo as an agent

As an agent, I want to add a todo for the person, so that something I notice is not lost.

## Acceptance criteria

- A title is required; a blank title returns "A todo needs a title."
- The list is optional and defaults to the first list; an unknown name returns "There is no list called X."
- Notes, a day written like 2026-06-09 and a flag are optional; a day that is badly written or does not exist returns "A day is written like 2026-06-09."
- A title over 500 characters returns "A title can have at most 500 characters."; notes over 2,000 return "Notes can have at most 2,000 characters."
- The result gives the new todo's id and its list name, and open windows show it.
- A refused call changes nothing.

## Related

- Design: [Agent todos](../designs/001-agent-todos.md)
- Decision: [Agents add and complete, nothing more](../decisions/001-agents-add-and-complete-only.md)
- Decision: [Dates are days, not times](../decisions/003-dates-are-days-not-times.md)
