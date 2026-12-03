---
type: story
importance: "Must have"
---

# See a project's board

As a person working on a project, I want to see its issues in To Do, In Progress and Done, so that I can tell what is next and what is moving.

## Acceptance criteria

- The Board has three columns, To Do, In Progress and Done, each with its count.
- Cards in a column run from high priority to low, and within a priority in the order they were made.
- A card shows its key, title, priority (as an icon and a word, never colour alone) and type.
- An empty column says "No Issues".
- At 640 points wide and above the three columns share the width. Below that they scroll sideways and the next column peeks.
- Choosing a card opens the issue, and its back button says "Board".
- A card's title wraps wherever it must, a long word or address included, for up to three lines and then ends in an ellipsis. The page never scrolls or scales sideways: below 640 points only the strip of columns does, inside its own box.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Board, Issues and Pages are views of one project](../decisions/004-board-issues-and-pages-are-views-of-one-project.md)
- Decision: [Every move has a way that is not dragging](../decisions/007-every-move-has-a-way-that-is-not-dragging.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
