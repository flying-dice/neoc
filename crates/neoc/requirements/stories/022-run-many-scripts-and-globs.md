---
type: story
importance: "Should have"
---

# Run a script by naming it

*Formerly "Run many scripts and globs in one command": several scripts and globs in one `run` are retired by [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md), which takes Lute's rule (`run` takes one script, and every argument after it is the script's). The retired criteria are kept below for the record.*

As a product engineer or CI author, I want to run a script by naming it, as I would with Lute, so that `neoc main.luau` does what `lute main.luau` does.

## Acceptance criteria

- `neoc main.luau a b`, whose first argument is neither a subcommand nor a flag and names a script (an existing file, or a name ending in `.luau` or `.lua`), runs the file as `neoc run main.luau a b` does, as Lute's command line takes `lute main.luau a b`: every argument after the file is the script's own, flags and further paths included. A subcommand or a flag named first keeps its meaning, and any other first word (`neoc bogus`, a removed command such as `build`) stays an unknown subcommand with status 2, as [story 024](024-rely-on-exit-status.md) requires.
- `neoc run` takes one script (a file, a folder or an archive): a second path after it is the script's argument, and a pattern (`tests/*.luau`) is a path like any other, not expanded by neoc.

**Status today:** met 1 and 2, by [the feature](../../features/022-run-many-scripts-and-globs.feature).

## Retired criteria

Retired by [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md) (7 December 2026), with the code that met them:

- `neoc run a.lua b.lua` ran the scripts in the order given, each in a fresh engine.
- An argument containing `*`, `?` or `[` was a glob, expanded by neoc and sorted by file name.
- A glob that matched nothing was an error `no matches for pattern: <pattern>` with status 1.
- Permissions were shared by the whole command.
- The first script that failed ended the command with status 1.
- A `.neoc` path anywhere in the list stopped the command before any script ran (a `.neoc` script is still refused: [decision 017](../decisions/017-retire-the-neoc-language.md)).
- A single path that is a folder or an archive was run as a package; with several paths each had to be a script file.

## Related

- Story: [Run test files and read the verdict](023-run-tests.md)
- Story: [Decide at a permission prompt](002-decide-at-a-permission-prompt.md)
