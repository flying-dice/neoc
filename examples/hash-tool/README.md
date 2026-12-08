# hash-tool

A command-line app with a native module of its own (`neoc init --kind app-rust`): `main.luau` prints each file's
SHA-256, and the hashing is Rust, in `rust/` (the [`sha2`](https://crates.io/crates/sha2) crate). The Rust reads the file
too, so the app loads no `@neoc/fs`.

## Build and run

```sh
cargo build --release --manifest-path rust/Cargo.toml     # (run from this folder) rust/target/release/libhash_tool.dylib (.so on Linux)
neoc run main.luau main.luau                              # <sha256>  main.luau   (the line `shasum -a 256` prints)
neoc compile                                              # ./hash-tool: one executable
./hash-tool main.luau
```

**neoc never runs cargo**: it only wrote these files so that cargo works. Rust is from <https://rustup.rs>. Linux or macOS (Windows is unsupported).

## In neoc

- `.luaurc` names cargo's output as the alias `hash_tool` (`./rust/target/release/libhash_tool`), so there is no copy
  step, and `main.luau` requires `@hash_tool`. `neoc.json` is only
  `"allow": ["hash_tool"]`: it names the native module by its bare name (it has the process's full power). Running the
  script allows it.
- `neoc run main.luau` runs it; every argument after it arrives as `_NEOC_ARGS`. (Running the folder as a package,
  `neoc run .`, or a zip of it is refused once the library is built: a package carries no native library. Ship the app
  with `neoc compile` instead.)
- **`neoc compile [dir] [--entry main.luau] [-o file]`** makes one executable from pieces already built; it runs no cargo.
  It is a copy of neoc with a payload: the app (the entry and every Luau file it requires), the modules `neoc.json`
  allows, and the native libraries among them, each at the path the app's alias reaches, with `.luaurc`. A library not
  built yet is an error saying to build it. The executable needs no `neoc.json`,
  `target/` or Luau files beside it; it extracts the library to `~/.cache/neoc/native/<sha256>/` when it starts.
  Rebuild the executable after updating neoc.
- The library is `rust/`, written as `neoc init --kind rust-lib` writes it: see [`fast_hash`](../fast_hash) for what each
  file is and how another project uses a native library.

## In NeoCloud

Not yet: NeoCloud loads no native module until an app carries its own in its `.app.ntar`
([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)). A node no longer installs native modules from its
`LUA_CPATH` ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)), and an app's folder, archive or bundle that
holds a `.so`/`.dylib` is refused. See [`fast_hash`](../fast_hash#in-neocloud).

## Footguns

- Build before you run or compile. A library built for another neoc is refused, naming both versions.
- Keep the module name the same in `rust/Cargo.toml` (`[lib] name`), in `rust/src/lib.rs` (the function), in `.luaurc`, in `neoc.json` and in the `require`.
- `RUSTFLAGS` in the environment replaces the flags in `.cargo/config.toml`, and with it the macOS link argument.
- Don't set `panic = "abort"`, and don't `unwrap` in a function Lua calls.
