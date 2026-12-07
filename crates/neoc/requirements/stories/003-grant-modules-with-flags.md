---
type: story
importance: "Must have"
---

# Grant modules with flags

As a product engineer or a CI author, I want to allow modules on the command line, so that a run never needs a prompt and the permissions are visible in the command.

## Acceptance criteria

- `--allow @neoc/http` allows `@neoc/http` for this run and nothing else.
- `--allow` can be repeated or given comma-separated names (`--allow @neoc/http,@neoc/fs`) with the same result.
- `--allow` adds to what `neoc.json` allows; the order of neoc's flags does not matter. neoc's flags come before the script: every argument after the script is the script's, so `neoc run main.luau --allow x` gives the script `--allow` and `x` and grants nothing, as `lute run` hands them over ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)).
- `-A` (`--allow-all`) allows every module for the run without asking.
- `--no-prompt` makes an unallowed module a refusal even at a terminal.
- When `-A` and `--no-prompt` are given together, everything is allowed: `-A` wins.
- A built-in module name (one that starts with `@`) that does not exist in a flag (`@neoc/jsn`) is an error that names the flag and lists the closest names, and the script does not start.
- `--allow my_lib` allows the native library `my_lib` by its bare name.
- `neoc compile` and `neoc bundle` take none of these flags.
- `NEOC_ALLOW` in the environment allows the modules it names, written as `--allow` takes them (`NEOC_ALLOW=@neoc/http,@neoc/fs`; blanks around a name and empty entries are ignored), wherever `--allow` applies: `neoc run` of a script, of `-e` and of a package. It is combined with `--allow`, `neoc.json`, the trust store and the prompt; it replaces none of them ([decision 030](../decisions/030-environment-variables-configure-the-allow-list.md)).
- A `neoc` that a script starts inherits `NEOC_ALLOW`, so it is allowed what its parent's environment allows; flags are not handed down.
- A namespaced module in `NEOC_ALLOW` that does not exist is an error that names `NEOC_ALLOW` and lists the closest names, and the script does not start. An empty `NEOC_ALLOW` allows nothing.
- A compiled executable loads only what it was built with, as it ignores `--allow`: `NEOC_ALLOW` does not reach it.

**Status today:** met 1 to 13 (criterion 3's flag order by [feature 021](../../features/021-pass-arguments-to-a-script.feature)), checked by [the feature](../../features/003-grant-modules-with-flags.feature) for 10 to 13. A bare name is not checked: a typo in a native library's name is found only when it is required, and the README says so.

## Notes

Whether `neoc compile` should accept `--allow` is part of open question 2.

No environment variable is spelt `-A`: every module a run needs can be named in `NEOC_ALLOW`. That does not keep the environment from granting full trust. A grant trusts everything its module can do ([decision 031](../decisions/031-a-grant-trusts-everything-the-module-can-do.md)), and `@lute/process` (or `@neoc/process`) runs any program, `neoc -A` included, and reads and writes the environment. So `NEOC_ALLOW=@lute/process` is effectively full trust for the whole process tree below the one it was set for, unseen in any command line.

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Decision: [Environment variables configure the allow list, alongside the flags](../decisions/030-environment-variables-configure-the-allow-list.md)
