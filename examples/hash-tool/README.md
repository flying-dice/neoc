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

- `main.luau` starts with `package.cpath = "./rust/target/release/lib?.dylib;./rust/target/release/lib?.so;" .. package.cpath`,
  cargo's output, so there is no copy step (`LUA_CPATH` would do the same from outside). `neoc.json` is only
  `"allow": ["hash_tool"]`: it names the native module by its bare name (it has the process's full power). Running the
  script allows it; running the folder or a zip of it asks you once to confirm that request.
- `neoc run main.luau` (or `neoc run .`, or a zip of the folder with the built library inside) runs it; every argument after it
  arrives as `_NEOC_ARGS`.
- **`neoc compile [dir] [--entry main.luau] [-o file]`** makes one executable from pieces already built; it runs no cargo.
  It is a copy of neoc with a payload: the app (the entry and every Luau file it requires), the modules `neoc.json`
  allows, and the native libraries among them, found on `package.cpath` (`LUA_CPATH` plus the templates the app's own
  Luau assigns). A library not built yet is an error saying to build it. The executable needs no `neoc.json`,
  `target/` or Luau files beside it; it extracts the library to `~/.cache/neoc/native/<sha256>/` when it starts.
  Rebuild the executable after updating neoc.
- The library is `rust/`, written as `neoc init --kind rust-lib` writes it: see [`fast_hash`](../fast_hash) for what each
  file is and how another project uses a native library.

## In NeoCloud

Not as it is: a NeoCloud app can't carry native code (a `.so`/`.dylib` in an app's folder, archive or bundle is refused).
To use this module in NeoCloud, treat it as a library: the operator builds it, installs `libhash_tool.<ext>` in a
directory and starts the node with `LUA_CPATH='/opt/neocloud/native/lib?.so;;'`, and an app declares
`"apis": ["hash_tool"]` and is granted it. That is the path [`fast_hash`](../fast_hash#in-neocloud) walks through.
(`sha256_file` reads the node's file system, which is exactly why only the operator can add it.)

## Footguns

- Build before you run or compile. A library built for another neoc is refused, naming both versions.
- Keep the module name the same in `rust/Cargo.toml` (`[lib] name`), in `rust/src/lib.rs` (the function), in `neoc.json` and in the `require`.
- `RUSTFLAGS` in the environment replaces the flags in `.cargo/config.toml`, and with it the macOS link argument.
- Don't set `panic = "abort"`, and don't `unwrap` in a function Lua calls.
