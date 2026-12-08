# {{name}}

A neoc app with a native module of its own, written in Rust: `main.luau` requires `@{{module}}`, which the crate in
`rust/` builds. Scaffolded by `neoc init`.

## Build and run

```sh
cargo build --release --manifest-path rust/Cargo.toml     # rust/target/release/lib{{module}}.dylib (.so on Linux)
neoc run main.luau                                        # hello, {{name}}   0.1.0
neoc compile                                              # ./{{name}}: one executable, no neoc.json or target/ needed
```

neoc never runs cargo for you: it only wrote these files, so that cargo works. Rust is from <https://rustup.rs>.

## What each file is

- `.luaurc`: the alias `{{module}}`, which leads to cargo's own output, `./rust/target/release/lib{{module}}`, so there
  is no copy step. `require` adds this platform's extension (`.dylib` on macOS, `.so` on Linux; Windows is not
  supported).
- `main.luau`: the app. It requires the module through that alias, `require("@{{module}}")`.
- `neoc.json`: `allow` names the module (a native module is allowed by its bare name).
- `.cargo/config.toml`: on macOS, tells the linker that the Luau C API is left for neoc to provide (`-undefined
  dynamic_lookup`). Cargo reads it from the folder it is run in and the ones above, so it works from here and from
  `rust/`. Linux needs nothing.
- `rust/`: the crate, written as `neoc init --kind rust-lib` writes it. `Cargo.toml` has one name for the package, the
  library and the Lua module, and one dependency, `neoc-module`, which brings exactly the mlua of the neoc that wrote
  this. `src/lib.rs` is an mlua-ir module (`#[mlua_ir::module(...)] mod api`) and `neoc_module::module!`, which makes
  the entry `require` calls and the ABI neoc checks.

## `neoc compile`

Packs a copy of neoc, the app (`main.luau` and every Luau file it requires), `.luaurc`, the modules `neoc.json` allows,
and the native libraries among them, each at the path its alias leads to. It refuses a library that is not built yet.
The executable extracts the libraries to `~/.cache/neoc/native/<sha256>/` when it starts and loads them as `neoc run`
would.

## Footguns

- Build before you run or compile: `cargo build --release` for `rust/`. A library built for another neoc is refused,
  naming both versions; rebuild after updating neoc.
- Keep the module name the same in `rust/Cargo.toml` (`[lib] name`), in `src/lib.rs` (`mlua_ir::module` and `module!`),
  in `.luaurc` and in `neoc.json`.
- `RUSTFLAGS` in the environment replaces the `rustflags` in `.cargo/config.toml`, and with it the macOS link argument.
- Don't set `panic = "abort"`, and don't `unwrap` in a function Lua calls (see `rust/src/lib.rs`).
