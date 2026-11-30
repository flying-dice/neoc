---
type: story
importance: "Should have"
---

# Recover from a failure

As a person using VOS, I want to see what went wrong and try again, so that a failure does not strand me.

## Acceptance criteria

- If the first load fails, the window shows the reason and a Try Again button that reloads the list.
- A save the host refuses keeps the editor open with every character intact and shows the reason in a banner; the banner clears when the text changes.
- Saving into a skill another window removed says "There is no such skill." and does not recreate it.
- A file over 200,000 characters shows a message in the editor's footer and cannot be saved.

## Related

- Design: [Skills window](../designs/002-skills-window.md)
