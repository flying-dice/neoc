---
type: story
importance: "Must have"
---

# Type and run commands

As a person using the shell, I want everything I type to reach the shell as I typed it, so that commands, editing keys and full-screen programs work as they do in any terminal.

## Acceptance criteria

- Typed characters, Return and Backspace reach the shell in the order they were typed, and its output appears as it is printed.
- Control keys work: Ctrl-C interrupts a running command, Ctrl-D on an empty line ends the shell, Ctrl-L clears the screen.
- Full-screen programs and colour output draw correctly: vim, less, htop and a 256-colour test pattern are the programs checked.
- The terminal takes keyboard focus whenever its window gains focus. While a shell runs, Tab goes to the shell; the bar’s actions are reached with Command-I (Session), Command-C, Command-V and Command-N.
- The shell’s own messages, such as “command not found”, appear in the terminal. They do not become window errors.

## Related

- Design: [Terminal window](../designs/002-terminal-window.md)
- Decision: [One window, one session](../decisions/002-one-window-one-session.md)
