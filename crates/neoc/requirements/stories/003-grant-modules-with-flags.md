---
type: story
importance: "Must have"
---

# Grant modules with flags

As a product engineer or a CI author, I want to allow modules on the command line, so that a run never needs a prompt and the permissions are visible in the command.

## Acceptance criteria

- `--allow lib:http` allows `lib:http` for this run and nothing else.
- `--allow` can be repeated or given comma-separated names (`--allow lib:http,std:fs`) with the same result.
- `--allow` adds to what `neoc.json` allows; the order of flags does not matter.
- `-A` (`--allow-all`) allows every module for the run without asking.
- `--no-prompt` makes an unallowed module a refusal even at a terminal.
- When `-A` and `--no-prompt` are given together, everything is allowed: `-A` wins.
- A namespaced module name that does not exist in a flag (`lib:jsn`) is an error that names the flag and lists the closest names, and the script does not start.
- `--allow my_lib` allows the native library `my_lib` by its bare name.
- `neoc compile` and `neoc bundle` take none of these flags.

**Status today:** met 1, 2, 3, 4, 5, 6, 8, 9; partly met 7 (a bare name is never checked: a typo in a native library's name is found only when it is required, see open question 6).

## Notes

Whether `neoc compile` should accept `--allow` is part of open question 2.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
