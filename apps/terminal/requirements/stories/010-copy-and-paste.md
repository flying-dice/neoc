---
type: story
importance: "Should have"
---

# Copy and paste

As a person moving text in and out of the terminal, I want to copy output and paste text, so that I can reuse what I see.

## Acceptance criteria

- Selecting text and choosing Copy puts it on the clipboard and shows “Copied” briefly. Copy is unavailable when nothing is selected.
- Paste in the More menu types the clipboard into the shell when a shell is running, and is unavailable otherwise.
- Pasting one line types it without asking.
- Command-C copies and Command-V pastes while the terminal has focus.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
