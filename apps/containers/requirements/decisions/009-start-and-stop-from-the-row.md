---
type: decision
decided_on: 2026-11-30
---

# Start and stop from the row, without asking

Each container row in a wide window has a switch that starts or stops it with no confirmation. In a narrow window, where the row is the way into the inspector, start and stop live in the inspector.

## Rationale

Stopping and starting are reversible and the most frequent things a person does here, so they should cost one tap. A switch also shows state a second way. A switch and a chevron cannot share a narrow row, so narrow gives the row to navigation. A paused container’s switch is off and Start resumes it, because Docker will not start a paused container.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Start, stop and restart a container](../stories/005-start-stop-restart.md)
- Story: [Browse containers](../stories/001-browse-containers.md)
