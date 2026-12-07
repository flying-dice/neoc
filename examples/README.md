# Examples: your own modules in neoc and NeoCloud

Four small projects, one for each kind `neoc init` writes, and a NeoCloud app that uses two of them. All are real and
checked (see [Checking the examples](#checking-the-examples)).

| Kind (`neoc init --kind`) | Example | What it is |
| --- | --- | --- |
| `app` | [`greeter-app`](greeter-app) | A program: `main.luau` plus its own files, and it uses the `text_utils` library from a sibling folder |
| `luau-lib` | [`text_utils`](text_utils) | A pure Luau library: `slugify`, `truncate` (by grapheme), `word_count` (uses `@neoc/unicode`) |
| `rust-lib` | [`fast_hash`](fast_hash) | A native (Rust) library over the `xxhash-rust` crate: `xxh3`, `bucket` |
| `app-rust` | [`hash-tool`](hash-tool) | An app with a native module of its own, over `sha2`; `neoc compile` makes one executable of it |
| a NeoCloud app | [`neocloud-demo`](neocloud-demo) | A JSON endpoint that uses `text_utils` (Luau) and `fast_hash` (native) |

## Which to pick

- **Luau library**: logic you can write in Luau. It is plain source, needs no permission of its own, runs in whatever
  sandbox the user has, and works unchanged in neoc and NeoCloud. Start here.
- **Native library**: you need a Rust crate, speed, or a system call Luau lacks. It is a `cdylib` on `neoc-module`, an
  mlua-ir module plus `neoc_module::module!`, as every module repository writes one; it runs with the process's full power, and is trusted by name (neoc: `allow`; NeoCloud:
  the operator puts it on the node's `LUA_CPATH`, then each app is granted it). Linux and macOS only.
- **App with a native module** (`app-rust`): a program that ships its own native code, in one project; `neoc compile` packs
  it into one executable. neoc only: NeoCloud apps cannot carry native files.

**neoc never runs cargo.** `neoc init` writes files so that `cargo build --release` works (and the script's first line points `package.cpath` at cargo's output, as a DCS hook does); you run cargo, from the example's folder (cargo reads `.cargo/config.toml`, which holds the macOS link flag, from where it runs).

## Use it in neoc / use it in NeoCloud

Everything is Lua 5.1's own module mechanism (manual §5.3): `require` looks in `package.loaded`, then `package.preload`,
then `package.path` (Luau files), then `package.cpath` (native libraries). Both start from the environment, `LUA_PATH`
and `LUA_CPATH` (`;;` in either stands for the default), and a script may assign them. Defaults:
`./?.luau;./?.lua;./?/init.luau;./?/init.lua` and `./?.so;./?.dylib` (`./?.dll` on Windows, where native modules are unsupported). `neoc.json` holds `allow` (what a package asks for, which whoever runs it confirms) and, in a package, `main`/`entry`; it is not a search path.

| | In neoc | In NeoCloud |
| --- | --- | --- |
| Luau library (`text_utils`) | [beside the script, `LUA_PATH`, or a `package.path` line](text_utils/README.md#in-neoc); [`neoc bundle`](text_utils/README.md#a-single-file-neoc-bundle) for one file | [a neighbour file in the app, or bundled in with `LUA_PATH`](text_utils/README.md#in-neocloud); declare `@neoc/unicode` |
| Native library (`fast_hash`) | [`package.cpath` line or `LUA_CPATH`, and `allow`](fast_hash/README.md#in-neoc) | [the operator starts the node with `LUA_CPATH`; the app declares and is granted it](fast_hash/README.md#in-neocloud) |
| App with a native module (`hash-tool`) | [`neoc run`, `neoc compile`](hash-tool/README.md#in-neoc) | [not possible: a native module is installed by the operator](hash-tool/README.md#in-neocloud) |
| Both together | [`greeter-app`](greeter-app/README.md#in-neoc) (`LUA_PATH`) | [`neocloud-demo`](neocloud-demo/README.md) |

## Checking the examples

[`spec/neoc/test_examples.py`](../spec/neoc/test_examples.py), part of the executable spec, keeps them honest. It
builds the two Rust examples with `cargo build --release` (the test runs cargo, neoc does not), runs each neoc example,
bundles `greeter-app` and `neocloud-demo`, and runs `neoc compile` on `hash-tool` and the executable it makes:

```sh
spec/.venv/bin/pytest spec/neoc/test_examples.py -q
```

Setting up `spec/.venv` is in [spec/README.md](../spec/README.md). The Rust builds need `cargo` and, the first time, the
network for crates.io; they go to a temporary target directory, never the workspace's.

## Notes

- The Rust examples are standalone cargo projects (each has `[workspace]`) and are listed in the repository's `exclude`:
  mlua's module mode cannot share a build with the workspace's `send` feature. `neoc init` writes the `neoc-module`
  dependency as a path relative to the new crate when it is inside the checkout `neoc` was built from (these examples use
  `../../crates/neoc-module`, so they work wherever the repository is cloned), and outside it as a git dependency pinned to
  the revision `neoc` was built from.
- `text_utils` is the one source of truth for the library. Nothing is copied into the apps by hand: neoc finds it
  through `LUA_PATH`, and NeoCloud gets it by bundling with the same `LUA_PATH` (see
  [`neocloud-demo`](neocloud-demo/README.md#the-two-libraries)).
