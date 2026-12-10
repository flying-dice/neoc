# {{name}}

A native module for neoc: a Rust `cdylib` that a script loads with `require("@{{module}}")`. Scaffolded by `neoc init`.

## Prerequisites

- Rust, from <https://rustup.rs>. Local development uses your Cargo toolchain.
- Linux or macOS (mlua's module mode has no Luau on Windows yet).

## Build and run

```sh
cargo build --release          # target/release/lib{{module}}.dylib (.so on Linux)
neoc run example.luau          # hello, world   0.1.0
```

## What each file is

- `Cargo.toml`: the package, the library and the Lua module share one name, `{{module}}`. Its one dependency,
  `neoc-module`, brings exactly the mlua and mlua-ir of the neoc that wrote this (`neoc_module::mlua`,
  `neoc_module::mlua_ir`); the `module` feature, on by default, is mlua's module mode (the Luau C API comes from
  neoc). `[workspace]` keeps the crate out of any workspace around it.
- `src/lib.rs`: the API as an mlua-ir module, `#[mlua_ir::module("{{module}}")] mod api { ... }`, then
  `neoc_module::module!({{module}}, api);`, which makes the `luaopen_{{module}}` that `require` calls and the
  `neoc_module_abi` that says which neoc, Luau and mlua the library was built for. It is the style of every module
  repository ([neoc-module-template](https://github.com/flying-dice/neoc-module-template)), so the crate grows into one
  without a rewrite.
- `.cargo/config.toml`: on macOS, tells the linker that the Luau C API is left for neoc to provide (`-undefined
  dynamic_lookup`). Linux needs nothing.
- `neoc.json`: `allow` names the module (a native module is allowed by its bare name, and has the process's full
  power).
- `.luaurc`: the alias `{{module}}`, which leads to cargo's own output, `./target/release/lib{{module}}`, so there is no
  copy step.
- `example.luau`: requires the module through that alias, `require("@{{module}}")`, and calls it.

## How `require` finds it

`require("@{{module}}")` is Luau's require-by-string: the alias in `.luaurc` leads to `./target/release/lib{{module}}`,
and `require` adds this platform's extension (`.dylib` on macOS, `.so` on Linux; Windows is not supported). The file is
opened, its `neoc_module_abi` is checked against this neoc, and its `luaopen_{{module}}` is called (the file's name
without a leading `lib`). A bare `require("{{module}}")` never finds a library: it says how to add the alias. The name
must match everywhere: the `[lib]` name, the name in `src/lib.rs` (`#[mlua_ir::module("{{module}}")]` and
`module!({{module}}, api)`), the alias, and `neoc.json`.

## Footguns

- A library built for another neoc is refused, naming both versions. Rebuild after updating neoc: the `neoc-module`
  dependency in `Cargo.toml` must be the one that neoc was built with (it brings mlua; add no mlua of your own).
- Don't set `panic = "abort"` in a profile: it would take neoc down instead of raising a Lua error.
- `RUSTFLAGS` in the environment replaces the `rustflags` in `.cargo/config.toml`, and with it the macOS link argument.
- Don't `unwrap`/`expect` in a function that Lua calls: return `mlua::Result`.

## Share and publish

Set the version in `Cargo.toml`. Keep `types/{{module}}.d.luau` in sync with your API. After building, review and commit the source, `Cargo.lock`, declarations, kit configuration and generated workflow at the root of your Git repository. Use a GitHub account that can push source, workflows and tags.

```sh
neoc github share --repo OWNER/REPOSITORY --create public
neoc github publish 0.1.0
```

For an existing repository omit `--create public`. The publish command tags the shared revision. GitHub Actions builds the three target libraries, checks the ABI and loading grants, and publishes the archives and checksums. Consumers run `neoc install OWNER/REPOSITORY@v0.1.0`.

The generated workflow uses the same SDK pin as your neoc. A development build needs its exact commit on GitHub. For a crate scaffolded inside the neoc source checkout, replace the checkout-relative SDK path with the workflow's Git tag or revision and regenerate Cargo.lock before sharing.
