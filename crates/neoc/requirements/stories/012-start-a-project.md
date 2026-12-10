---
type: story
importance: "Must have"
---

# Start a project of the right kind

As a product engineer or core engineer, I want `neoc init` to write a correct project, so that I start from something that runs and builds.

## Acceptance criteria

- `neoc init my-app --kind app` creates `main.luau`, `greet.luau`, `greet.test.lua`, `neoc.json` (`{ "allow": [] }`), `.luaurc` (strict) and `README.md` in `my-app`, and `neoc run main.luau` then runs.
- `--kind luau-lib` creates a module file named after the package, an `example.luau`, a test, `neoc.json` (allowing `@neoc/test` for the test), `.luaurc` and `README.md`, and `neoc run example.luau` runs.
- Without `--kind` at a terminal (stdin), neoc offers a Luau package and a native Rust/Cargo package alongside the two app kinds and asks for a number or a name, asking again on anything else.
- Without `--kind` and without a terminal, neoc stops with `say what to make with --kind app|luau-lib|rust-lib|app-rust`.
- The name is the folder's unless `--name` says otherwise; a module's name is the name with `-` replaced by `_`.
- For the kinds that have a module (every kind but `app`), a name that is empty, uses characters other than letters, digits, `_` and `-`, starts with a digit, is a keyword in Rust or Luau, or would collide with a crate (`mlua`, `neoc_module`, `std`, `core`, `alloc`) is refused with a message.
- `neoc init` never overwrites a file: when any file it would write exists, it writes nothing and names the files.
- The directory is created when it does not exist.
- When done it prints how many files it wrote, in which folder, and lists them.
- An `app` or a `luau-lib` is typed from the start: it also gets a `loom.config.luau` that depends on the `neoc-types` package at this neoc's version (`types-v<version>`; a development build pins its commit), a `.luaurc` that aliases `neoc` and `lute` into where `lute pkg install` puts that package (`Packages/neoc-types@types-v<version>/`, or `Packages/neoc-types@<commit>/tooling/neoc-types/types/`), and a `.vscode/settings.json` that names its `globals.d.luau`, the standard platform and luau-lsp's new solver; neoc says to run `lute pkg install` ([story 032](032-every-runtime-api-is-typed.md), [decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)).

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 (criterion 6 is for the kinds that have a module, which is every kind but `app`, so the `app` kind accepting any name is as stated). Corrected from the earlier vault: neoc does not print a "next step" line, and an existing file stops the whole command instead of being skipped.

## Notes

The executable [starter spec](../../../../spec/neoc/test_012_start_a_project.luau) checks the exact file lists and selects both library kinds at a terminal by number and by name. The Luau library entry, export rules and native release inputs serve the [package author](041-author-a-package.md).

The four kinds are recorded in [Offer four project kinds](../decisions/013-offer-four-project-kinds.md).

## Notes (decided)

neoc itself works offline and needs no toolchain; building the module is the person's own Rust toolchain's job, with its usual network access ([decision](../decisions/023-neoc-works-offline-and-needs-no-toolchain.md)).

## Related

- Design: [neoc init flow](../designs/003-neoc-init.md)
