---
type: story
importance: "Must have"
---

# Read logs

As a person debugging a container, I want to read its recent output, so that I can see why it is misbehaving.

## Acceptance criteria

- The inspector opens on Logs, showing the last 200 lines in a monospace, selectable card.
- While the container is running the lines refresh without the person asking, at least every 2 seconds.
- A stopped container still shows its last lines and says it is stopped.
- A container that has written nothing says so.
- A long line wraps; no line is cut off.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Read everything live; keep only recipes](../decisions/006-read-everything-live.md)
