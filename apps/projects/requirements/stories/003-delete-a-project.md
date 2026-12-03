---
type: story
importance: "Should have"
---

# Delete a project

As a person finishing a piece of work, I want to remove a project I no longer need, so that my list stays relevant.

## Acceptance criteria

- Delete Project is in the project's More menu, in red.
- It asks "Delete 'Website'? Its issues and its pages are deleted with it." with Cancel and Delete.
- Delete removes the project, its issues and its pages, and the window shows the first project that is left.
- Cancel changes nothing.
- A long project name in the question is cut in the middle after three lines, so the alert stays on the screen.

## Related

- Design: [Projects window](../designs/002-projects-window.md)
- Decision: [Deleting says what goes with it](../decisions/009-deleting-says-what-goes-with-it.md)
- Decision: [Projects and project: two columns that collapse to a stack](../decisions/006-two-columns-that-collapse-to-a-stack.md)
- Decision: [Long content stays inside its box](../decisions/011-long-content-stays-inside-its-box.md)
