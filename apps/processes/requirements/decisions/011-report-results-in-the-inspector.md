---
type: decision
decided_on: 2026-11-30
---

# Report the result of an ending in the inspector, not in an alert

The result of an ending ("Asked postgres to quit.", "Stopped postgres." or a refusal sentence) is a card in the inspector, below the buttons. It is not an alert.

## Rationale

Apple's alert guidance says not to use an alert merely to inform, and an alert would hide the list the person is about to look at to see whether the program went away. The card stays until another program is chosen. One reading follows every ending, whatever the refresh interval (even Never), so the list shows whether the program went away.

## Related

- Story: [Ask a program to quit](../stories/007-ask-a-program-to-quit.md)
- Story: [Force a program to stop](../stories/008-force-a-program-to-stop.md)
- Story: [End only the program I chose](../stories/009-end-only-the-program-you-chose.md)
- Design: [Processes window](../designs/001-processes-window.md)
