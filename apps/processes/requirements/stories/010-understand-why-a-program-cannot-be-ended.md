---
type: story
importance: "Must have"
---

# Understand why a program cannot be ended

As a person who cannot end a program, I want to be told why, so that I know whether to wait, choose again or ask someone.

## Acceptance criteria

- When ending is unavailable, Terminate and Force Terminate are disabled and the reason is shown beside them.
- A program that quits while chosen stays visible, marked "Has quit", with "That program has quit."
- A system process shows that it belongs to a user with more rights and to ask an administrator.
- A program that has only just started shows that Processes cannot tell it apart from another program yet and to choose it again in a moment.
- A program that has already exited but has not been cleared by the program that started it (a zombie) shows that only its parent can clear it, and its parent can be followed.
- Processes itself shows that it cannot stop the program it runs inside.
- Each reason is one or two plain sentences; none shows a code.

## Related

- Design: [Processes window](../designs/001-processes-window.md)
- Decision: [Say why ending is unavailable instead of hiding it](../decisions/005-say-why-ending-is-unavailable.md)
