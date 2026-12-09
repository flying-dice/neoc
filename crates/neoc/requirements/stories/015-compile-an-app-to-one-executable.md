---
type: story
importance: "Should have"
---

# Compile an app to one executable

As a home-lab user or product engineer, I want one file I can copy to a machine and run, so that I do not need neoc, a project folder or Rust on that machine.

## Acceptance criteria

- `neoc compile [dir] [--entry main.luau] [-o file]` writes an executable, by default named for the folder and placed in it, and prints `built <path>`: a copy of neoc with the app attached.
- The app is the entry and every Luau file it requires, the modules `neoc.json` allows, and the native libraries among them. Each library is found where the app's literal `require` of a path or an alias reaches it inside the app's folder (story 010, criterion 14); a granted library that none reaches (required by its bare name, by a name built at run time, not built yet, or not at all) is refused, saying how to add the alias, and `LUA_CPATH` is never read. The `.luaurc` and `.config.luau` files on the way from each bundled file, and each file a literal `./` path names, up to the app's folder are carried, and the executable reads configuration only from those, so a Luau file it reads from disk where it runs keeps the app's aliases and a `.luaurc` there is never read. What it carries is held to the package limits (decision 014).
- A native library that is not built yet, where a `require` of a path or an alias leads, is refused as not built, naming the file looked for and saying to run `cargo build --release`; one no `require` leads to is refused with the message above, which also says to build it; one built for another neoc is refused as at run time.
- The executable runs on a machine with no `neoc.json`, no `target/` folder, no Luau files and no cargo beside it.
- At start the executable extracts its native libraries to `~/.cache/neoc/native/<sha256>/`, reaches each at its path in the app and checks their ABI.
- `neoc compile` runs no cargo and builds no library.
- A missing entry stops the command with an error that names the entry (`--entry`).
- The executable is a copy of the neoc that built it, so it runs on the operating system and processor of that neoc, and its native libraries are those of that platform.
- A Luau file the app requires by a literal relative path (`require("./adder")`) or a local alias is in the executable as in a bundle (story 014, criterion 9), so the executable run from any directory, with the app's sources gone, gives the result the source gives, and what the runtime refuses it refuses. A Luau file reached that way counts against the bound on the Luau files compile reads (`the Luau files neoc compile reads to find the app's libraries would be over 32 MiB`) before the executable's size does. The limit on module globals in story 014 applies to the executable too: a module's global variables are shared with the script and the other bundled modules, not private to it as under `neoc run`.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9 (criterion 9 is Alpha A4; the regression is `a_compiled_executable_of_relative_requires_runs_from_a_separate_directory` in `crates/neoc/tests/package.rs`). Criteria 2, 3 and 5 changed when the bare-name lookup through `package.cpath` was retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728), breaking). The cache folder is looked up only when there is a library to extract, so an executable that carries none needs no home folder. Criterion 8 is inferred from the code and has no test.

## Related

- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
- Decision: [Allow-all executables are a deliberate escape hatch](../decisions/020-allow-all-executables-are-a-deliberate-escape-hatch.md)
- Decision: [An executable is a copy of neoc with the app appended](../decisions/018-an-executable-is-a-copy-of-neoc.md)
