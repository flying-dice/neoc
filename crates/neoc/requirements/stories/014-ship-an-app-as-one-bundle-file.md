---
type: story
importance: "Should have"
---

# Ship an app as one bundle file

As a product engineer, I want to turn a script and the Luau files it requires into one file, so that I can send one `.luau` file and it runs anywhere neoc runs.

## Acceptance criteria

- `neoc bundle main.luau -o app.luau` writes one `.luau` file that holds the script and every Luau file it requires by a literal `require("name")`, found through `package.path`, and prints `built app.luau`.
- `neoc run app.luau` runs the bundle with no `LUA_PATH` and no neighbouring files, and each bundled file runs once however often it is required.
- `std:`, `lib:`, `vnd:` and native requires inside a bundle go to the loaders as always, and are checked against the allowed modules.
- No native library is ever written into a bundle.
- The bundle's header comment carries the project's manifest: `neoc.json`'s `allow`, and the contents of a `neocloud.json` beside the script (without `main` or `entry`).
- The header is information for a host such as NeoCloud: `neoc run app.luau` takes its permissions from flags, the nearest `neoc.json` and the prompt, as for any script.
- A missing entry, or a required file that is not UTF-8 text, stops the bundle step with an error that names the file.
- A Luau file required in a way that is not a literal name (a computed name, a path assigned at run time) is not in the bundle, and the bundle step says so.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8 (`neoc bundle` and `neoc compile` warn on stderr, `warning: <file>:<line>: require with a computed name: ...`, for each `require` whose name is computed, and `warning: <file>:<line>: package.path is assigned at run time: ...` for each assignment to `package.path`, since files found only through it are not in the bundle; a `require` or an assignment in a comment is not warned about).

## Notes

A literal name in a comment counts as a require, so a bundle can hold more than it uses, never less.

## Related

- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
