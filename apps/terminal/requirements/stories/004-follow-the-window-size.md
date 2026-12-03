---
type: story
importance: "Must have"
---

# Follow the window size

As a person with a resizable window or a rotating iPad, I want the shell to know how big the window is, so that full-screen programs and long lines fit.

## Acceptance criteria

- The shell is told the number of columns and rows the canvas holds when it starts and after every resize.
- When a bar appears or goes (the status bar, the key bar), the rows change and the shell is told.
- The size is never below 2 × 2 or above 1,000 columns × 500 rows, however small or large the window is.
- The Session sheet shows the current size in columns and rows.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
