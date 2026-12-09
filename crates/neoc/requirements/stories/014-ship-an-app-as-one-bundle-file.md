---
type: story
importance: "Should have"
---

# Ship an app as one bundle file

As a product engineer, I want to turn a script and the Luau files it requires into one file, so that I can send one `.luau` file and it runs anywhere neoc runs.

## Acceptance criteria

- `neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires by a literal `require("name")`, found through `package.path`, and prints `built app.luau`.
- `neoc run app.luau` runs the bundle with no `LUA_PATH` and no neighbouring files, and each bundled file runs once however often it is required.
- `@neoc/*` and native requires inside a bundle go to the loaders as always, and are checked against the allowed modules.
- No native library is ever written into a bundle.
- The bundle's header comment carries the project's manifest: `neoc.json`'s `allow`, and the contents of a `neocloud.json` beside the script (without `main` or `entry`).
- The header is information for a host such as NeoCloud: `neoc run app.luau` takes its permissions from flags, the nearest `neoc.json` and the prompt, as for any script.
- A missing entry, or a required file that is not UTF-8 text, stops the bundle step with an error that names the file.
- A Luau file required in a way that is not a literal name (a computed name, a path assigned at run time) is not in the bundle, and the bundle step says so.
- A Luau file an app requires by a literal relative path (`require("./adder")`, `require("../util")`), or by an alias (`require("@lib/adder")`), is in the bundle when the runtime's own `require` finds a Luau file there from the requiring file (the bundle asks that `require` itself, so an `init` file's scope, the nearest alias, a configuration it refuses and the reading of `.` and empty path components are the runtime's), and the bundle gives the result the source gives: `neoc run app.luau` from a directory with none of the app's files, and from another directory by the bundle's path, with the module run with the arguments, once, and under the one identity it has under `neoc run` (a relative path and an alias for one file are one module). A path the runtime refuses (two candidate files, two `init` files, a file called `init`, an `init` file at the app's root asking for a neighbour, a folder stepped through that is not there) or that reaches no Luau file is not in the bundle, and is refused or looked up where the bundle runs as it was; a relative path that leaves the app's folder is not in the bundle either, and the bundle step says so. Of what the bundle finds by those requires, nothing outside the app's folder is read: a file or configuration there, or reached through a link that leads out of it, is left to the runtime where the bundle runs; the entry named on the command line is read as given, as before. That bound is for relative paths and aliases: a bare name found through `package.path` is looked for where `package.path` says, `LUA_PATH` included (criterion 1), so a library in a folder beside the app is in the bundle (`a_bundle_holds_a_library_found_through_lua_path_beside_the_app` in `crates/neoc/tests/package.rs`; the greeter example). One difference from `neoc run` remains: a module found by path has global variables of its own under `neoc run`, and a bundled module shares the script's, so a bundled app that relies on a module's globals staying private is not yet equivalent ([design 005](../designs/005-package-bundle-and-compile.md#relative-and-alias-requires-in-a-bundle)).

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9 (criterion 9 is Alpha A4; the regression is `a_bundle_of_relative_requires_runs_from_a_separate_directory` in `crates/neoc/tests/package.rs`; before it, `require("./adder")` in a bundle read the file from the working directory and failed anywhere else; `@self`, `@neoc`, `@lute`, `@std`, `@batteries`, a library and a package's aliases are not in a bundle, and were not before ([Alpha A4](../../../../plans/alpha-beta-rc1.md); sealed alias support belongs to the `.app.ntar`, design 009); `neoc bundle` and `neoc compile` warn on stderr, `warning: <file>:<line>: require with a computed name: ...`, for each `require` whose name is computed, and `warning: <file>:<line>: package.path is assigned at run time: ...` for each assignment to `package.path`, since files found only through it are not in the bundle; a `require` or an assignment in a comment is not warned about).

## Notes

A literal name in a comment counts as a require, so a bundle can hold more than it uses, never less.

## Related

- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
