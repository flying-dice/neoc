---
type: story
importance: "Should have"
---

# Reach the keys a touch screen lacks

As a person using an iPad or phone without a keyboard, I want Esc, Tab, Ctrl and the arrow keys, so that I can use editors, history and interrupts.

## Acceptance criteria

- When the device has no hardware keyboard (and always below 700 points wide), a key bar at the bottom has Esc, Tab, Ctrl, Up, Down, Left and Right while a shell runs.
- Each key’s hit area is at least 44 × 44 points and the seven fit in a 320-point window.
- Ctrl applies to the next key only. While it waits it shows as on, and its accessible name says so.
- With a hardware keyboard at 700 points or wider there is no key bar. When a status bar appears, the key bar stays at the bottom and the status bar sits above it.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [A key bar on touch widths](../decisions/007-a-key-bar-on-touch-widths.md)
