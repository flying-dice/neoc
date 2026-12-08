# 2026-12-08 · neoc compile resolves aliases with the runtime's own resolver

`neoc compile` finds the libraries and configuration files an executable carries by asking neoc's own resolver, the one `neoc run` and the executable use, instead of reading `.luaurc` with a JSON parser of its own. A lenient parser took files Luau refuses (an unquoted key), so compile could write an executable whose alias then failed to resolve; a strict one refused files Luau takes (trailing commas).

- **What Luau reads, compile reads.** mlua 0.12.2 reads a `.luaurc` as JSON only when it starts with `{` and then `"` or `}`; anything else is run as Luau configuration. Luau's JSON reader takes `//` comments after the first key, single or double quoted strings and trailing commas, and refuses an unquoted key, a `--` comment and an unknown key.
- **A `.luaurc` the runtime cannot read** is carried as it is: `neoc compile` warns, naming the file and the runtime's message, nothing is reached through it, and the executable fails at the `require` that reads it with the message `neoc run` gives. A grant reached only through it is looked for on `package.cpath`, where an unbuilt one stops compile. (Superseded the same day: [the bare-name lookup is retired](2026-12-08-the-bare-name-lookup-is-retired.md), and such a grant is refused with the alias to add.)
- **More is followed.** Aliases in `.config.luau` and `@self` now reach a library at compile time, as they do at run time. Names built at run time still are not.
- **Nothing runs.** No Luau file of the app is run and no library is opened at compile time; only a `.config.luau`, which the resolver runs to read its aliases, as at run time.

Conditions: neoc built on mlua 0.12.2 and Luau 0.740 (`luau0-src` 0.22.0). Supersedes the `.luaurc` reading in [the entry that shipped libraries inside executables](2026-12-08-libraries-ship-inside-compiled-executables.md).

Evidence: [feature 010](../../../crates/neoc/features/010-use-a-native-module.feature) (`@ac-14`), [design 005](../../../crates/neoc/requirements/designs/005-package-bundle-and-compile.md).
