---
type: story
importance: "Must have"
---

# Build my native module with cargo and no surprises

As a core engineer, I want the files `neoc init` writes to build with plain cargo, so that I never need a build tool from neoc and the footguns are explained where I will hit them.

## Acceptance criteria

- `neoc init --kind rust-lib` writes `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json`, `.luaurc`, `example.luau`, `README.md`, `bench/kit.toml`, `types/<name>.d.luau` and `.github/workflows/release.yml`. `.luaurc` names cargo's own output as the module's alias (`{ "aliases": { "<name>": "./target/release/lib<name>" } }`), and `example.luau` requires it as `require("@<name>")`.
- In `Cargo.toml` the package name, the `[lib]` name and the Lua module name are one identifier, and the crate type is `cdylib`.
- `neoc-module` is the crate's one NeoC dependency and brings exactly the mlua this neoc was built with: `Cargo.toml` has no `mlua` of its own, and its default `module` feature turns on `neoc-module/module` (mlua's module mode).
- `src/lib.rs` declares the API as `#[mlua_ir::module("<name>")] mod api { ... }` and ends with `neoc_module::module!(<name>, api);`, the style of every module repository.
- On macOS `.cargo/config.toml` passes `-undefined dynamic_lookup`, so `cargo build --release` links.
- Comments in the generated files name the footguns: a mismatched name, `RUSTFLAGS` replacing the config, `panic = "abort"`, `unwrap` in a callback.
- `--kind app-rust` writes a Luau app whose `.luaurc` names `./rust/target/release/lib<name>` as the module's alias, which `main.luau` requires as `require("@<name>")`, plus the library crate in `rust/`.
- Local project commands leave building the library and writing Cargo.lock to the author’s Cargo toolchain. Explicit native GitHub publishing builds the committed source on release runners. [Author a package](041-author-a-package.md)
- `neoc.json` of a Rust kind allows the new module by name.
- The `neoc-module` dependency is a path relative to the crate when the project is made inside a checkout of this repository. Otherwise, it is a git dependency on the release tag this neoc was built for (`tag = "vX.Y.Z"`, set by the release workflow) or, outside a release build, on the revision this neoc was built from. In that case `neoc init` also says so: the module is pinned to that commit, which has to be pushed to the repository before `cargo build` can fetch it; a release scaffold prints no such note.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 (the tag pin by the release workflow's `NEOC_RELEASE_TAG`; the commit pin and the push note by unit tests of `neoc init`; a published release is the one place a tag scaffold builds from a fresh checkout). The footguns are in comments of `Cargo.toml` (the mismatched name, `panic = "abort"`), `src/lib.rs` (`unwrap`) and `.cargo/config.toml` (`RUSTFLAGS`), and in the generated `README.md`. Building needs the person's own cargo and crates.io, by decision. In the neoc image the dependency's `rev` is the commit the image was built from (build argument `REVISION`).

## Notes

A source-export build without a release tag or full 40-character lowercase hexadecimal Git commit cannot identify the SDK and workflow to publish. It refuses a standalone native package before writing files and explains how to supply the source commit when building neoc. A local app can still use its checkout's SDK by relative path.

The user wanted a project that follows `dcs-studio`'s `rust-dll` template: one name, comments that explain footguns. The `.gitignore` of `app-rust` is in `rust/`.

On 2026-12-06 the user moved the scaffold from plain mlua (`mlua` pinned in `Cargo.toml`, `#[mlua::lua_module]` and `neoc_module::abi!();`) to the style of [neoc-module-template](https://github.com/flying-dice/neoc-module-template): one pin through `neoc-module`, an mlua-ir module and `neoc_module::module!`, which the module kit's `doctor --strict` accepts, so a scaffolded crate grows into a module repository without a rewrite.

## Notes (decided)

neoc itself works offline and needs no toolchain; building the module is the person's own Rust toolchain's job, with its usual network access ([decision](../decisions/023-neoc-works-offline-and-needs-no-toolchain.md)).

## Related

- Design: [neoc init flow](../designs/003-neoc-init.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
