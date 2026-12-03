---
type: requirements-index
status: "DRAFT"
---

# Todos product requirements

Todos is where a person keeps what they need to do, in smart lists and lists of their own, and where agents read the open todos, add one and tick one off.

## Objective

Let a person capture a todo in seconds, see what needs doing today, and trust that what an agent added or finished is on the same board they are looking at.

## Context

A todo has a title, optional notes, an optional due day, a flag and a done state, and belongs to one list. A person uses the Todos window; agents use three operations (list, add, complete). One person owns the todos; there is no sharing.

Grounded in a single read of the current app, done at the user's request, summarised in plain words (who uses it, what people and agents do, what operations exist). The vault describes the intended product: where a story differs from today's behaviour it is a product choice, recorded in a decision or an open question, not a defect in the app. The design was made from this vault, not from the app's code.

## Stories

- [Browse todos](stories/001-browse-todos.md)
- [Add a todo](stories/002-add-a-todo.md)
- [Complete and restore a todo](stories/003-complete-and-restore-a-todo.md)
- [Rename a todo](stories/004-rename-a-todo.md)
- [Set notes, a due day and a flag](stories/005-set-notes-due-and-flag.md)
- [Delete a todo](stories/006-delete-a-todo.md)
- [Add a list](stories/007-add-a-list.md)
- [Delete a list](stories/008-delete-a-list.md)
- [Recover from a failure](stories/009-recover-from-a-failure.md)
- [Follow changes an agent makes](stories/010-follow-agent-changes.md)
- [List todos as an agent](stories/011-list-todos-as-an-agent.md)
- [Add a todo as an agent](stories/012-add-a-todo-as-an-agent.md)
- [Complete a todo as an agent](stories/013-complete-a-todo-as-an-agent.md)

## Designs

- [Agent todos](designs/001-agent-todos.md) (API proposal)
- [Todos window](designs/002-todos-window.md) (UI; Swift prototype in [prototype/Todos.swift](prototype/Todos.swift))

## Decisions

- [Agents add and complete, nothing more](decisions/001-agents-add-and-complete-only.md)
- [Smart lists are fixed and computed](decisions/002-smart-lists-are-fixed-and-computed.md)
- [Dates are days, not times](decisions/003-dates-are-days-not-times.md)
- [Every edit is saved at once](decisions/004-every-edit-is-saved-at-once.md)
- [Delete a todo at once and offer Undo](decisions/005-delete-a-todo-at-once-and-offer-undo.md)
- [The list you are in decides where a new todo goes](decisions/006-where-a-new-todo-goes.md)
- [Lists, todos and todo: three columns that collapse to a stack](decisions/007-three-columns-that-collapse-to-a-stack.md)
- [Completed todos leave the open lists](decisions/008-completed-todos-leave-open-lists.md)
- [List names are unique](decisions/009-list-names-are-unique.md)
- [New lists take the next colour, and it can be changed](decisions/010-new-lists-take-the-next-colour.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each todo's title, its list, day and flag, whether it is done, field errors, and the result of delete and Undo. Tap targets are at least 44 points. Text is at least 4.5:1 against its background in light and dark; overdue is never shown by colour alone (it is also semibold).
- **Responsive layout.** Three columns from 900 points wide, two with a Lists button from 700, a stack of full-width columns below that. Every function stays available down to 360 by 420.
- **Reliability.** A failed change never loses what was typed. Todos persist across closing and reopening the window.
- **Limits.** Title at most 500 characters; notes at most 2,000; list name at most 60. Each limit is enforced identically for a person and for an agent.
- **Days.** A due day is a calendar day; a day that does not exist is refused wherever it is entered.
- **Freshness.** The open window shows an agent's change without action. "Today" and the red overdue days update when the person's local day changes, with the window open.

## Out of Scope

- Subtasks, priorities beyond the flag, tags, recurring todos, times of day and reminders.
- Sharing a list with other people.
- Agents editing, flagging, deleting or un-completing todos, and agents creating or deleting lists.
- Moving a todo to another list, and manual ordering.
- Renaming or recolouring a list after it is made.
- Search.
- Import and export.

## Open questions

- Should agents be able to un-complete a todo, or does that stay with the person? Today they cannot, which leaves an agent unable to correct its own mistake.
- Should a todo move between lists, and a list be renamed or recoloured? Neither exists today; the details show the list read-only. See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
- How long should the Undo offer after a delete stay, and should Undo also cover completing, and deleting a list? See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
- Should the window have search? With many todos, All is only scrollable. See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
- Should overdue todos in Today be grouped under an Overdue heading instead of mixed by day? See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
- Should the person be able to order todos by hand within a list?
- Should completed todos be cleared or archived after a time? The board shows at most the 500 most recent today.
- Should an agent be able to change a todo after adding it (notes, day, flag), or is add-and-complete enough?
- Is it right that an empty-looking list (all done) says "No Todos" rather than celebrating it?
- Should list names be unique case-insensitively, as proposed, or should duplicates be allowed with agents given the list id? See [List names are unique](decisions/009-list-names-are-unique.md).
- Should cancelling the New List sheet with a typed name ask first? See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
- Are the limits in the Non-functional requirements right for real use?
- Should the sidebar be hideable at wide widths too, as Apple's guidance suggests? See [Known limits](designs/002-todos-window.md#known-limits-and-decisions-needed).
