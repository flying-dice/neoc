---
type: story
importance: "Must have"
---

# Understand a failure from its message

As a product engineer, a core engineer or someone reading a CI log, I want every module, permission and packaging failure to say what happened, where, and what to do, so that I never have to read neoc's source to fix a run.

## Acceptance criteria

- A denied module shows the module, the call site and the three fixes (see [Be refused clearly when there is nobody to ask](004-refuse-clearly-without-a-terminal.md)).
- A module that cannot be found lists everything tried, in `package.loaders` order, and the closest built-in names when the name looks like one.
- An ABI mismatch names both strings and says what to rebuild.
- A native library that is not built yet names the file it looked for and says to run `cargo build --release`.
- A `neoc.json` that is invalid names the file and what is wrong, and shows what the file should look like.
- An unknown module in a flag or `neoc.json` names where it was written and lists the closest names.
- An archive over a limit names the limit.
- A runtime error in a script shows the file and line, as `<path>:<line>` as Lute writes it, in the script and in every file it requires by path or by name.
- A failure of the command line itself (not of a script) is one line starting `error:`.
- Module, permission, configuration and payload failures carry a stable code (`neoc::E0001` module not found, `E0002` corrupt payload, `E0003` engine start-up, `E0004` permission denied, `E0005` unknown allowed module, `E0006` configuration).

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 (8, and 2 and 10 for a misspelt `@neoc/` name, by [the feature](../../features/017-understand-a-failure.feature); `neoc compile` says to run `cargo build --release`; a bare `require` at run time of a name that was allowed by name lists the files tried, says how to require a native library through an alias, and adds the same advice).

## Related

- Design: [Permission prompt and refusal](../designs/001-permission-prompt-and-refusal.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
