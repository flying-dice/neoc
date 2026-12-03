---
type: story
importance: "Must have"
---

# Move an issue between columns

As a person working a project, I want to move an issue to another column, so that the board shows where the work is.

## Acceptance criteria

- I can drag a card onto another column. While dragging, the card's place shows faded, the target column is outlined and shows the card at its top, and a column that cannot take it shows nothing.
- I can do the same without dragging: the card's actions menu has Move to To Do, Move to In Progress and Move to Done, the same actions are offered to VoiceOver, and the issue's Status picker changes it too.
- A move shows "Moved to In Progress" with Undo. Undo returns the card.
- Dropping on the column the card is already in changes nothing.
- A failed move leaves the card where it was and shows the reason in the banner.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Every move has a way that is not dragging](../decisions/007-every-move-has-a-way-that-is-not-dragging.md)
- Decision: [Board, Issues and Pages are views of one project](../decisions/004-board-issues-and-pages-are-views-of-one-project.md)
