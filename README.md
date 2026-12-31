# neoc

neoc is a Luau runtime and developer toolchain written in Rust. 
neocloud is a web application platform for building and running services using luau. 
neocloud apps are a collection of services deployed to neocloud along with a homepage app.

Rust is the foundation of neoc & neocloud due to the ecosystem and cross platform base, it gives a rich set of
crates that we can expose over a thin mapping layer letting us build web services easily.

neoc is a Rust web platform with a Luau scripting engine. Using a references-first design, @neoc/* APIs let you script 
your app in Luau while Rust manages the underlying data, keeping Lua VM memory pressure as low as possible.

Features:
- neoc cli
  - @lute apis
  - @neoc apis
  - Granular security controls
  - Otel Included
  - Profiling
  - Debugging
- neocloud platform
  - console
  - ipc communication between apps
  - Granular security controls
  - @neocloud apis
    - sql
    - kv
    - more to come...
- neocloud apps
  - dashboard
  - notes, calculator, etc...
  - apps marketplace

The neoc ecosystem aims to be a complete re-write of the modern web application stack focused on supply chain management, 
extensibility by native modules first, scriptable runtime on top. Luau brings all this together because it embedds easily 
provides excellent sandboxing and is simple by design.

### neoc — the runtime and developer toolchain

neoc aims to be a drop in compatible runtime for [Lute](https://github.com/luau-lang/lute). Its a batteries included
set of APIs extending the @lute/* apis with additional @neoc/* apis for building web applications.

neoc additionally supports native modules so you bring vendor specific apis straight over from Rust exposed into the 
neoc lua runtime.

- **Lute compatibility.** Run existing Lute scripts and packages using familiar Luau APIs and module semantics.
  neoc intends to always be compatible with lute, but neoc retains its own CLI and toolchain.
- **Batteries included.** The first-party `@neoc/*` APIs cover the common needs of everyday projects.
  These apis cover everyday needs when building web services and limit the supply chain risk, most intend to sit 
  over mature Rust crates hooking into the Rust ecosystem with a thin layer.
- **Native extensions.** Make it straightforward to build, distribute and vendor native modules for use in neoc
  and neocloud, with explicit permissions. Specialist integrations such as AWS ship in independent packages.

### neocloud — the self-hosted application platform

neocloud brings the convenience of platforms such as Cloudflare or Vercel to infrastructure you own. It embeds the
neoc VM in a persistent server environment, so developers can deploy Luau applications and use common platform
abstractions like KV, Records or SQL rather than provision infrastructure for every application.

The initial audience is home and homelab operators. Start with a single machine and use the bundled Postgresql, 
or bring your own database and multiple web servers.

Applications are published to the connected storage layer (PostgreSQL by default) and scale up and down with traffic.

neocloud comes with a dashboard so you can see all your deployed applications and services and manage their permissions.

### neocloud apps — personal computing on your own infrastructure

[neocloud apps](https://github.com/flying-dice/neocloud-apps) is an optional desktop experience
built on neocloud. It brings independently deployed web applications together through an integrated interface, 
while leaving neocloud available as a headless application platform in its own right. Build additional applications
or just run the neocloud apps desktop. 

## Install

NeoC and NeoCloud install separately, from a [GitHub release](https://github.com/flying-dice/neoc/releases), each
download checked against the release's `SHA256SUMS`. Linux (x86_64, arm64) and macOS (arm64; Intel Macs are not
supported, [decision 039](crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)) use
[scripts/install.sh](scripts/install.sh); Windows uses [scripts/install.ps1](scripts/install.ps1), for NeoC only.

### NeoC

Linux or macOS, in a shell:

```sh
curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash
```

Native Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.ps1 | iex
```

The released v0.3.2 Windows binary needs the MinGW GCC C++ runtime (`libstdc++-6.dll` and its supporting libraries) on
`PATH`. After adding the installer directory to `PATH` as the installer guides, open a new terminal and run
`neoc --version`. The current release workflow links that runtime statically, so later releases are not expected to
need it.

### NeoCloud

Linux or macOS, in a shell:

```sh
curl -fsSL https://raw.githubusercontent.com/flying-dice/neoc/main/scripts/install.sh | bash -s -- neocloud
```

Releases have no native Windows NeoCloud binary. On Windows, run the Linux one inside WSL: start a WSL shell first
(`wsl` in CMD or PowerShell), then run the command above there. Piping the script into `bash.exe` or `wsl.exe` straight
from CMD is refused, so nothing is installed by mistake.

`neoc` and `neocloud` each install only the product named; the script installs NeoC when given no name. To install both
in one go, name both: `... | bash -s -- neoc neocloud`.

### Images

Or run them from their images, for linux/amd64 and linux/arm64. `edge` follows `develop`; a release adds its version
tags.

```sh
docker run --rm ghcr.io/flying-dice/neoc:edge --version
docker run --rm ghcr.io/flying-dice/neocloud:edge --help
```

This repository publishes `neoc` and `neocloud` only to GHCR. On Docker Hub, [NeoC2](https://github.com/flying-dice/neoc2) publishes `flyingdice/neoc` and `flyingdice/neocloud`. Use the GHCR references above for the legacy runtime.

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
| [crates/neocloud](crates/neocloud) | neocloud, the `neocloud` platform for Luau apps, and its requirements |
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
