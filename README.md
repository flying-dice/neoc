# NeoC

A Luau runtime, a self-hosted application platform, and an optional personal computing environment. Build with Luau,
run applications on your own infrastructure, and make that infrastructure useful from day one.

## Product ambition

The NeoC ecosystem is three independently useful products. NeoC is not merely a runtime for NeoCloud, and NeoCloud
does not require NeoCloud Apps.

### NeoC — the runtime and developer toolchain

NeoC aims to be to [Lute](https://github.com/luau-lang/lute) what Bun is to Node: a compatible, batteries-included
runtime with its own developer toolchain and an extensible ecosystem.

- **Lute compatibility.** Run existing Lute scripts and packages using familiar Luau APIs and module semantics.
  Compatibility is the foundation, not the finished product; NeoC retains its own CLI and toolchain.
- **Batteries included.** The first-party `@neoc/*` APIs cover the common needs of everyday projects, including
  databases such as SQLite and MySQL, configuration formats such as TOML, and other general-purpose capabilities.
  The ambition is to cover the needs of roughly 80% of projects without requiring a large dependency tree.
- **Native extensions.** Make it straightforward to build, distribute and vendor native modules for use in NeoC
  and NeoCloud, with explicit permissions. Specialist integrations such as AWS can live in independent packages;
  they do not need to become part of the first-party catalogue.

**RC1:** Lute compatibility, the native extension mechanism and the entire existing first-party module catalogue,
qualified to production-grade standards. Existing capabilities are a minimum, not a menu of candidates for removal.
Breaking API changes remain acceptable before 1.0.

### NeoCloud — the self-hosted application platform

NeoCloud brings the convenience of platforms such as Cloudflare Workers to infrastructure you own. It embeds the
NeoC VM in a persistent server environment, so developers can deploy Luau applications and use common platform
abstractions rather than assemble infrastructure for every application.

The initial audience is home and homelab operators. Start with a single machine, or use a NAS hosting a shared
database and a pair of inexpensive compute nodes, such as Raspberry Pis, behind a load balancer. The aim is to
keep applications available when a compute node fails, without requiring a separate application scheduler.

Application execution is demand-driven: the node receiving a request retrieves the application from shared storage
and activates it when needed. A warm application can remain resident while resources permit; memory pressure can
trigger eviction, and subsequent requests can activate it again. Applications should not depend on affinity to a
particular node or on local in-memory state surviving eviction.

**RC1:** a production-grade hosting environment for home and homelab deployments, including single-machine operation,
multi-machine resilience, HTTP services, scheduled events, queues, KV, SQL and the rest of the existing platform
abstractions. The existing capability set is the minimum release scope; do not regress it. The exact catalogue is
to be inventoried against the implementation. Enterprise fleet management is not the focus of this release.

### NeoCloud Apps — personal computing on your own infrastructure

[NeoCloud Apps](https://github.com/flying-dice/neocloud-apps) is an optional, Synology DSM-like desktop experience
built on NeoCloud. It brings independently deployed web applications together through an integrated interface using
iframes, while leaving NeoCloud available as a headless application platform in its own right.

**RC1:** a useful collection of applications from day one, with breadth comparable in ambition to a NAS application
ecosystem such as Synology's, rather than feature-for-feature parity. The exact launch portfolio is to be agreed;
existing applications are the starting point.

These are product goals and release commitments, not a claim that every capability is already shipped. The
[NeoC requirements](crates/neoc/requirements/index.md) and
[NeoCloud requirements](crates/neocloud/requirements/index.md) describe the detailed product behaviour and current
qualification work.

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
