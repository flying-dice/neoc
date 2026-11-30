---
type: story
importance: "Must have"
---

# Start, stop and restart a container

As a person running containers, I want to start, stop or restart a container in one step, so that I can fix or pause a service quickly.

## Acceptance criteria

- Each row has a switch that starts a stopped container and stops a running one, with no confirmation.
- The inspector has Start or Stop, and Restart; Restart is unavailable for a container that is not running.
- While Docker works on a container its switch is replaced by a spinner, and the row stays readable.
- A start Docker refuses (a host port already in use, for example) leaves the container stopped and shows Docker’s own words in the banner.
- Start on a paused container resumes it. A restarting container shows its switch on and Stop stops it.
- On narrow widths the row has no switch (it opens the inspector); Start and Stop remain in the inspector.
- Every control that changes state announces the new state to assistive technology.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Start and stop from the row, without asking](../decisions/009-start-and-stop-from-the-row.md)
- Decision: [Field errors beside the field; Docker refusals in a banner](../decisions/008-field-errors-beside-the-field.md)
