# NeoC

NeoC is a Luau runtime, `neoc`, and NeoCloud, `neocloud`, a platform for Luau apps built on it: between Lambda and
Workers, it hot-deploys apps from a laptop to a multi-node cluster.

## Install

From a [GitHub release](https://github.com/flying-dice/neoc/releases), for Linux (x86_64, arm64) and macOS (arm64; Intel Macs are not supported, [decision 039](crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)), checked against the release's `SHA256SUMS` ([scripts/install.sh](scripts/install.sh); on Windows,
[scripts/install.ps1](scripts/install.ps1) installs `neoc`):

```sh
curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash -s -- neoc neocloud
```

Or run them from their images, for linux/amd64 and linux/arm64. `edge` follows `develop`; a release adds its version
tags.

```sh
docker run --rm ghcr.io/flying-dice/neoc:edge --version
docker run --rm ghcr.io/flying-dice/neocloud:edge --help
```

The images are also on Docker Hub as `flyingdice/neoc` and `flyingdice/neocloud`. The only release so far, v0.1.0,
predates the script (`neoc` for Linux x86_64 and Windows, no `SHA256SUMS`): until the next one, use the images.

## Quick start

In an empty folder:

```sh
neoc init --kind app            # writes main.luau, a module, its test and neoc.json
neoc run main.luau              # prints "hello from <folder name>"
```

See [examples/](examples) for projects to start from.

## Native modules

Extensions are native modules: shared libraries, distributed separately from `neoc` and `neocloud`, that a script
loads with `require("<name>")` once granted. A module builds on [`neoc-module`](crates/neoc-module), specifies itself
with [`neoc-module-spec`](crates/neoc-module-spec), and is tested, benched and profiled in the
[module kit](tooling/module-kit). Start a module repository from the template,
[neoc-module-template](https://github.com/flying-dice/neoc-module-template);
[neoc-vnd-simd-json](https://github.com/flying-dice/neoc-vnd-simd-json) is the reference module made from it.

## Repository layout

| path | what it holds |
|---|---|
| [crates/neoc](crates/neoc) | the `neoc` CLI, and its requirements |
| crates/neoc-vm* | the Luau runtime and its standard and library modules |
| [crates/neocloud](crates/neocloud) | NeoCloud, the `neocloud` platform for Luau apps, and its requirements |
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
