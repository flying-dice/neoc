# {{name}}

A native module for neoc: a Rust `cdylib` that a script loads with `require("{{module}}")`. Scaffolded by `neoc init`.

## Prerequisites

- Rust, from <https://rustup.rs>. neoc never runs cargo for you: it only wrote these files, so that cargo works.
- Linux or macOS (mlua's module mode has no Luau on Windows yet).

## Build and run

```sh
cargo build --release          # target/release/lib{{module}}.dylib (.so on Linux)
neoc run example.luau          # hello, world   0.1.0
```

## What each file is

- `Cargo.toml`: the package, the library and the Lua module share one name, `{{module}}`. `mlua` is pinned to exactly
  the version of the neoc that wrote this, with `module` (the Luau C API comes from neoc) and `macros`. `[workspace]`
  keeps the crate out of any workspace around it.
- `src/lib.rs`: plain mlua. `#[mlua::lua_module]` on `pub fn {{module}}` makes the `luaopen_{{module}}` that `require`
  calls, and `neoc_module::abi!();` is the one line neoc adds: it says which neoc, Luau and mlua the library was built
  for.
- `.cargo/config.toml`: on macOS, tells the linker that the Luau C API is left for neoc to provide (`-undefined
  dynamic_lookup`). Linux needs nothing.
- `neoc.json`: `allow` names the module (a native module is allowed by its bare name, and has the process's full
  power).
- `example.luau`: puts cargo's own output on `package.cpath`, so there is no copy step, then requires the module and
  calls it. `?` is the module name, and cargo's file is `lib<name>.<ext>`, hence `lib?.dylib` and `lib?.so`. (`lib?.dll`
  is reserved for Windows.) `LUA_CPATH` does the same from outside.

## How `require` finds it

`require("{{module}}")` is Lua's (manual §5.3): it tries `package.preload`, then Luau files by `package.path`, then each
`package.cpath` template with `?` replaced by `{{module}}`, here
`./target/release/lib{{module}}.dylib`. The file is opened, its `neoc_module_abi` is checked against this neoc, and its
`luaopen_{{module}}` is called. The name must match everywhere: the `[lib]` name, the function in `src/lib.rs`, and the
string passed to `require`.

## Footguns

- A library built for another neoc is refused, naming both versions. Rebuild after updating neoc: `mlua` and the
  `neoc-module` dependency in `Cargo.toml` must be the ones that neoc was built with.
- Don't set `panic = "abort"` in a profile: it would take neoc down instead of raising a Lua error.
- `RUSTFLAGS` in the environment replaces the `rustflags` in `.cargo/config.toml`, and with it the macOS link argument.
- Don't `unwrap`/`expect` in a function that Lua calls: return `LuaResult`.
