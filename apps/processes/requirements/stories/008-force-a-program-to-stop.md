---
type: story
importance: "Must have"
---

# Force a program to stop

As a person whose program ignores a polite request, I want to stop it at once, so that it releases the machine.

## Acceptance criteria

- Force Terminate is offered next to Terminate, with a line that says it stops the program at once and it cannot save.
- Choosing Force Terminate asks for confirmation that says the program cannot save its work and the action cannot be undone; Cancel sends nothing.
- On confirmation the program is stopped and the result is stated, for example "Stopped postgres."
- On a system that can only stop a program at once, only Force Terminate is offered and the line says so.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Two ways to end a program, and never silently the stronger one](../decisions/002-two-ways-to-end-never-silently-escalated.md)
- Decision: [Confirm every ending, and say what it does](../decisions/003-confirm-every-ending.md)
- Decision: [Report the result of an ending in the inspector, not in an alert](../decisions/011-report-results-in-the-inspector.md)
