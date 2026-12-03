---
type: story
importance: "Must have"
---

# Read the output

As a person reading what a command printed, I want output that is readable in colour and that I can scroll back through, so that I can find what a command said.

## Acceptance criteria

- The sixteen terminal colours and the default text each have at least 4.5:1 contrast with the canvas.
- The canvas is black in both the light and the dark appearance. The bars above and below it follow the appearance.
- The last 5,000 lines are kept and can be scrolled back to. Older lines are dropped.
- At the default Text Size, text is the system monospaced font at 13 points on 18-point lines; bold is semibold, and the cursor is a steady block with at least 3:1 contrast.
- While the person has scrolled back, new output does not move the view and a Latest button returns to the newest line. Typing also returns to it.
- Nothing dims or recolours the output in any state, so its contrast is the palette’s.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [The canvas is always dark](../decisions/004-the-canvas-is-always-dark.md)
