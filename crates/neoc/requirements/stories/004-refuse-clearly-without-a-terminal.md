---
type: story
importance: "Must have"
---

# Be refused clearly when there is nobody to ask

As a CI author or a script in a pipe, I want an unallowed module to fail with the reason and the fixes, so that a pipeline never hangs on a prompt and I can fix it from the log alone.

## Acceptance criteria

- When stdin or stderr is not a terminal (CI, a pipe, a redirect) and an unallowed module is required, the run does not wait for input.
- The same refusal happens with `--no-prompt` at a terminal.
- The error names the module, shows the file, line and column of the `require` and the source line, and lists three fixes: add the module to `"allow"` in `neoc.json`, run with `--allow <module>`, or run with `-A`.
- The process exits with status 1.
- A script that catches the error with `pcall` can read the same message.
- A refusal writes nothing to disk.

**Status today:** met 1, 2, 3, 4, 5, 6. The framed source snippet is cut from the file the refused `require` is in (the entry script, or another Luau file of the script or package), not always from the entry.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
