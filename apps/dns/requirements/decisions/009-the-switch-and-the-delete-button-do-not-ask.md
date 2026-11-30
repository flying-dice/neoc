---
type: decision
decided_on: 2026-11-30
---

# The switch does not ask, and Delete offers Undo instead of asking

Turning the server off takes effect without a confirmation. Deleting a name takes effect at once too, and the message that follows names the address and offers Undo for at least 7 seconds (and the Undo shortcut).

## Rationale

Both are quickly reversed, and a confirmation on every use would slow the routine path. For a delete, Undo is the reversal the platform guidelines (FEED-19 in the styleguide) prefer to a prompt. Judgement; the open question asks whether turning the server off should offer Undo too.

## Related

- Story: [Turn the server on and off](../stories/002-turn-the-server-on-and-off.md)
- Story: [Delete a name](../stories/005-delete-a-name.md)
- Design: [DNS window](../designs/002-dns-window.md)
