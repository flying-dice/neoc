---
type: story
importance: "TBD"
---

# Recover from a calculation failure

As a Calculator user, I want to understand why an action failed and get back to calculating, so that I can continue with my work.

## Acceptance criteria

- Dividing by zero displays an error that explains why the calculation failed.
- After a calculation error, typing a number starts a fresh entry.
- If a key press fails, the display keeps the last successful value and a subsequent successful press continues from it.

## Related

- Design: [Keypad calculation](../designs/001-keypad-calculation.md)
