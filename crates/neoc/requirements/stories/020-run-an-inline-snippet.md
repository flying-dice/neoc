---
type: story
importance: "Should have"
---

# Run an inline snippet

As a product engineer, I want to run a line of Luau from the command line, so that I can try an expression or a module without making a file.

## Acceptance criteria

- `neoc run -e 'print(1 + 2)'` (or `--eval`) runs the snippet and prints `3`.
- There is one source of program text: `-e <source>` stands where a script would, so every argument after the source is the snippet's, a script path included (`neoc run -e 'print(...)' a.luau` hands the snippet `a.luau`), and an `-e` after a script is the script's argument ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)).
- A fault in the snippet names the chunk `<eval>`.
- Permissions work as for a script: an unallowed module is asked about or refused, with the call site `<eval>:<line>` and the source line.
- The arguments after the source are the snippet's, as for a script ([Pass arguments to a script](021-pass-arguments-to-a-script.md)): `neoc run -e 'print(...)' a b`.
- `require` finds Luau files from the working directory.

**Status today:** met 1, 2, 3, 4, 5, 6.

*Inferred from the code and its tests; the README names `--eval` only in passing.*

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
