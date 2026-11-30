---
type: story
importance: "Must have"
---

# End only the program I chose

As a person ending a program, I want to be sure that only the program I looked at is ended, so that a busy machine can never make me stop the wrong thing.

## Acceptance criteria

- Ending reaches only the exact program that was chosen, even if its PID has since been given to another program.
- If the PID now belongs to another program, nothing is stopped and the person is told so.
- If the program has already quit, nothing is stopped and the person is told so.
- Each window has one chosen program; the backend holds at most 64 chosen programs and drops the oldest.
- A window releases its previous choice when it chooses another; if another window's choices push the oldest out, ending is disabled at once rather than refused afterwards.
- A chosen program that is no longer held (for example after the backend restarted) stays shown, ending is disabled, and the person is told to choose it again.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Hold the exact program, not its number](../decisions/004-hold-the-exact-program.md)
