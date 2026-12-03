---
type: decision
decided_on: 2026-11-30
---

# A key bar on touch widths

While a shell is running and the device has no hardware keyboard, a bar of Esc, Tab, Ctrl and the arrows sits at the bottom of the window; below 700 points wide it is always there. Terminal has no settings screen.

## Rationale

An iPad’s on-screen keyboard has no Esc, Ctrl or arrows, and without them editors, history and interrupts are out of reach. A full-screen iPad is wider than 700 points and still needs them, so width alone is not the rule: whether a keyboard is attached is. The prototype stands in for that with a flag and with width below 700; how the real signal is read is open on the index.

## Related

- Story: [Reach the keys a touch screen lacks](../stories/011-reach-keys-a-touch-screen-lacks.md)
- Design: [Terminal window](../designs/002-terminal-window.md)
