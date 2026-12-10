---
type: design
---
# neoc init flow

## UX mockup

```
$ neoc init my-app
What do you want to make?
  1. app       a script and the modules it may load
  2. luau-lib  a Luau package other scripts require
  3. rust-lib  a native package built with Rust and Cargo
  4. app-rust  an app with a Rust module of its own
> 1
wrote 8 files in my-app:
  main.luau
  greet.luau
  greet.test.lua
  neoc.json
  README.md
  .luaurc
  .vscode/settings.json
  loom.config.luau
run `lute pkg install` in my-app to install the type definitions your editor reads (neoc-types v0.4.0, as loom.config.luau says)

$ neoc init fast-hash --kind rust-lib
wrote 11 files in fast-hash:
  ...

$ neoc init fresh < /dev/null
error: say what to make with --kind app|luau-lib|rust-lib|app-rust
```

The question goes to stderr and is asked only when stdin is a terminal; it takes a number or a name and asks again on anything else. The mockup is neoc's output today. neoc prints no "next step": the README tells which command follows each kind.

## Notes

| Kind | Files | Then |
|---|---|---|
| `app` | `main.luau`, `greet.luau`, `greet.test.lua`, `neoc.json` (`{ "allow": [] }`), `.luaurc` (strict, aliases `neoc` and `lute` into the installed `neoc-types` package), `.vscode/settings.json`, `loom.config.luau` (the `neoc-types` dependency at this neoc's version), `README.md` | `neoc run main.luau` |
| `luau-lib` | `init.luau`, `.gitignore`, `.gitattributes`, `<module>.luau`, `example.luau`, `<module>.test.lua`, `neoc.json` (`{ "allow": ["@neoc/test"] }`), `.luaurc`, `.vscode/settings.json`, `loom.config.luau`, `README.md` | `neoc run example.luau` |
| `rust-lib` | `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json` (the module), `.luaurc`, `example.luau`, `README.md`, `bench/kit.toml`, `types/<module>.d.luau`, `.github/workflows/release.yml` | `cargo build --release`, then `neoc run example.luau` |
| `app-rust` | `main.luau`, `neoc.json` (the module), `.cargo/config.toml`, `README.md`, and the crate in `rust/` (`Cargo.toml`, `src/lib.rs`, `.gitignore`) | `cargo build --release --manifest-path rust/Cargo.toml`, then `neoc run main.luau` or `neoc compile` |

- The name is the folder's unless `--name` is given; a folder with no name (`/`) needs `--name`. A module's name is the name with `-` replaced by `_`.
- Names for kinds with a module must be letters, digits, `_` and `-`, not start with a digit, not be a Rust or Luau keyword and not be `mlua`, `neoc_module`, `std`, `core`, `alloc` or `_`. The `app` kind checks nothing.
- If any file it would write already exists, nothing is written and the files are named (`already there, and not overwritten: ...`). A folder on the way to a file (`.vscode`) that is a link or a junction is refused, so nothing is written outside the project.
- The type definitions are not written by neoc: they are the `neoc-types` package, which `lute pkg install` fetches from the release's tag ([story 032](../stories/032-every-runtime-api-is-typed.md), [decision 040](../decisions/040-type-definitions-ship-as-a-package-a-project-installs.md)); the `.vscode/settings.json` turns on luau-lsp's standard platform (not Roblox), its new solver (Lute's definitions need it) and the globals' definitions file. The folder is made when missing.
- A Luau library also gets a publishable `init.luau` entry and export rules for its development configuration. A native library also gets its declarations, release job and module configuration for the existing archive contract ([author workflow](../stories/041-author-a-package.md)).
- The luau-lib module is a flat `<module>.luau`; `<module>/init.luau` also loads but is not generated.
- `neoc init` never runs the next step. The `neoc-module` dependency is a relative path inside a checkout of this repository and otherwise a git dependency on the revision this neoc was built from, by decision, with the user's own Rust toolchain.

### Rust files

- `Cargo.toml`: `cdylib`; `neoc-module`, the one pin, which brings this neoc's mlua and mlua-ir; features `default = ["module"]`, `module = ["neoc-module/module"]`; its own `[workspace]`; no `Cargo.lock`.
- `src/lib.rs`: `use neoc_module::{mlua, mlua_ir};`, `#[mlua_ir::module("<name>")] mod api { ... }` and `neoc_module::module!(<name>, api);`, the module template's style.
- `.cargo/config.toml`: `-undefined dynamic_lookup` on macOS.
- `.luaurc` names cargo's output as the module's alias (`./target/release/lib<name>`, `./rust/target/release/lib<name>` in `app-rust`), and `example.luau` and `main.luau` require it as `require("@<name>")`.
- Comments name the footguns; the generated `README.md` names `RUSTFLAGS` too.

## Related

- Story: [Start a project of the right kind](../stories/012-start-a-project.md)
- Story: [Build my native module with cargo and no surprises](../stories/013-build-a-native-module-with-cargo.md)
- Decision: [neoc is not a Rust toolchain: it never runs cargo](../decisions/008-never-run-cargo.md)
- Decision: [Offer four project kinds](../decisions/013-offer-four-project-kinds.md)
