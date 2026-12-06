# NeoC

NeoC is a Luau runtime, `neoc`, and a hosting solution built on it, `neocloud`, which runs any service a NeoC
project defines.

## Install

Download `neoc` (and `neocloud`) for your platform from the
[latest release](https://github.com/flying-dice/neoc/releases/latest), or run the images:

```sh
docker run --rm ghcr.io/flying-dice/neoc --version
docker run --rm ghcr.io/flying-dice/neocloud --help
```

The images are also on Docker Hub as `flyingdice/neoc` and `flyingdice/neocloud`.

## Quick start

```sh
neoc init                       # start a project
neoc run main.luau              # run a script
```

See [examples/](examples) for projects to start from.

## Native modules

Extensions are native modules: shared libraries, distributed separately from `neoc` and `neocloud`, that a script
loads with `require("<name>")` once granted. Build one from the
[module template](https://github.com/flying-dice/neoc-module-template) with
[`neoc-module`](crates/neoc-module) and test, bench and profile it in the
[module kit](tooling/module-kit). [neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json) is a
complete example.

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
