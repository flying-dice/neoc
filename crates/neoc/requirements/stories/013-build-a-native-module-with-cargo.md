---
type: story
importance: "Must have"
---

# Build my native module with cargo and no surprises

As a core engineer, I want the files `neoc init` writes to build with plain cargo, so that I never need a build tool from neoc and the footguns are explained where I will hit them.

## Acceptance criteria

- `neoc init --kind rust-lib` writes `Cargo.toml`, `src/lib.rs`, `.cargo/config.toml`, `.gitignore`, `neoc.json`, `example.luau` and `README.md`.
- In `Cargo.toml` the package name, the `[lib]` name and the Lua module name are one identifier, and the crate type is `cdylib`.
- `mlua` is pinned to exactly the version this neoc was built with, with `luau`, `module` and `macros`.
- `src/lib.rs` is plain mlua with `#[mlua::lua_module]` and one extra line, `neoc_module::abi!();`.
- On macOS `.cargo/config.toml` passes `-undefined dynamic_lookup`, so `cargo build --release` links.
- Comments in the generated files name the footguns: a mismatched name, `RUSTFLAGS` replacing the config, `panic = "abort"`, `unwrap` in a callback.
- `--kind app-rust` writes a Luau app that points `package.cpath` at `./rust/target/release/`, plus the library crate in `rust/`.
- No `neoc` command runs cargo, builds a library or edits a `Cargo.lock`.
- `neoc.json` of a Rust kind allows the new module by name.
- The `neoc-module` dependency is a path relative to the crate when the project is made inside a checkout of this repository. Otherwise, it is a git dependency on the release tag this neoc was built for (`tag = "vX.Y.Z"`, set by the release workflow) or, outside a release build, on the revision this neoc was built from.

**Status today:** met 1, 2, 3, 4, 5, 6, 7, 8, 9, 10. The footguns are in comments of `Cargo.toml` (the mismatched name, `panic = "abort"`), `src/lib.rs` (`unwrap`) and `.cargo/config.toml` (`RUSTFLAGS`), and in the generated `README.md`. Building needs the person's own cargo and crates.io, by decision. In the neoc image the dependency's `rev` is the commit the image was built from (build argument `REVISION`).

## Notes

The user wanted a project that follows `dcs-studio`'s `rust-dll` template: one name, plain mlua, comments that explain footguns. The `.gitignore` of `app-rust` is in `rust/`.

## Notes (decided)

neoc itself works offline and needs no toolchain; building the module is the person's own Rust toolchain's job, with its usual network access ([decision](../decisions/023-neoc-works-offline-and-needs-no-toolchain.md)).

## Related

- Design: [neoc init flow](../designs/003-neoc-init.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
