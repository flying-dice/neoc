# NeoC

NeoC is a Luau runtime, `neoc`, and a hosting solution built on it, `neocloud`, which runs any service a NeoC
project defines.

## Install

Both run from their images, for linux/amd64 and linux/arm64. `edge` follows `develop`; a release adds its version
tags.

```sh
docker run --rm ghcr.io/flying-dice/neoc:edge --version
docker run --rm ghcr.io/flying-dice/neocloud:edge --help
```

The images are also on Docker Hub as `flyingdice/neoc` and `flyingdice/neocloud`. `neoc` binaries are attached to
each [GitHub release](https://github.com/flying-dice/neoc/releases); until a release includes `neocloud`, use its
image.

## Quick start

In an empty folder:

```sh
neoc init --kind app            # writes main.luau, neoc.json and a test
neoc run main.luau              # prints "hello from <folder name>"
```

See [examples/](examples) for projects to start from.

## Native modules

Extensions are native modules: shared libraries, distributed separately from `neoc` and `neocloud`, that a script
loads with `require("<name>")` once granted. A module builds on [`neoc-module`](crates/neoc-module), specifies itself
with [`neoc-module-spec`](crates/neoc-module-spec), and is tested, benched and profiled in the
[module kit](tooling/module-kit). Start from [neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json),
a complete module.

## Repository layout

| path | what it holds |
|---|---|
| [crates/neoc](crates/neoc) | the `neoc` CLI, and its requirements |
| crates/neoc-vm* | the Luau runtime and its standard and library modules |
| [crates/neocloud](crates/neocloud) | the `neocloud` hosting server, and its requirements |
| [crates/neoc-module](crates/neoc-module), [crates/neoc-module-spec](crates/neoc-module-spec) | what a native module builds and specifies itself with |
| [tooling/module-kit](tooling/module-kit) | the module kit image: spec, bench, profile and coverage for a native module |
| [spec/](spec) | executable requirements against the Docker images |
| [_docs/](_docs) | guides: extending the runtime, permissions, performance, tuning |

## Develop

Read [AGENTS.md](AGENTS.md) first: work starts from the requirements of the product it changes. Then:

```sh
cargo test
```

## Licence

MIT or Apache-2.0, at your option.
