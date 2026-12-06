---
type: story
importance: "Should have"
---

# Run many scripts and globs in one command

As a product engineer or CI author, I want one command to run several scripts or every file matching a pattern, so that I can run a whole test folder with one line.

## Acceptance criteria

- `neoc run a.lua b.lua` runs the scripts in the order given, each in a fresh engine: globals and `package.loaded` are not shared between scripts.
- An argument containing `*`, `?` or `[` is a glob, expanded by neoc itself (so it works quoted, and on shells that do not expand) and sorted by file name; `**` matches through folders, and `*` and `?` stay within one folder.
- A glob that matches nothing is an error `no matches for pattern: <pattern>` with status 1; nothing is silently ignored.
- Permissions are shared by the whole command: a module asked about once is not asked about again by the next script, and an allow once answer holds for all of them.
- The first script that fails ends the command with status 1; later scripts do not run.
- A `.neoc` path anywhere in the list stops the command before any script runs.
- A single path that is a folder or an archive is run as a package; with several paths each must be a script file.
- `neoc main.luau a b`, whose first argument is neither a subcommand nor a flag and names a script (an existing file, or a name ending in `.luau` or `.lua`), runs the file as `neoc run main.luau -- a b` does, as Lute's command line takes `lute main.luau a b`: every argument after the file is the script's own, flags and further paths included. A subcommand or a flag named first keeps its meaning, and any other first word (`neoc bogus`, a removed command such as `build`) stays an unknown subcommand with status 2, as [story 024](024-rely-on-exit-status.md) requires.

**Status today:** met 1 to 8 (criterion 4 by construction: every script gets the same policy object; no test covers it; criterion 8 by [the feature](../../features/022-run-many-scripts-and-globs.feature)). A `*` or `?` stays within one folder (`t/*.luau` does not reach `t/sub/`); only `**` goes through folders.

*Inferred from the code and its tests; this resolves the earlier open question on shared grants.*

## Related

- Story: [Run test files and read the verdict](023-run-tests.md)
- Story: [Decide at a permission prompt](002-decide-at-a-permission-prompt.md)
