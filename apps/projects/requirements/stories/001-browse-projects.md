---
type: story
importance: "Must have"
---

# Browse projects

As a person using VOS, I want to see my projects and how much is open in each, so that I can pick up where I left off.

## Acceptance criteria

- The sidebar lists projects in the order they were made. Each row shows a coloured tile, the name, the key, and the number of issues not yet Done.
- The open project stays highlighted. Choosing another opens its Board.
- With no projects the window says "No Projects" and offers New Project.
- If the open project is deleted elsewhere, the window shows the first project, or the empty state when none is left.
- The list reloads without action when the app reconnects to the host.
- A name longer than its row is cut with an ellipsis; a key is at most five characters and always shows whole.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Board, Issues and Pages are views of one project](../decisions/004-board-issues-and-pages-are-views-of-one-project.md)
- Decision: [Projects and project: two columns that collapse to a stack](../decisions/006-two-columns-that-collapse-to-a-stack.md)
- Decision: [Colour is assigned, not chosen](../decisions/001-colour-is-assigned-not-chosen.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
