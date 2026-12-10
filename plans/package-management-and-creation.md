# Package management and creation

**Planning draft, 10 December 2026.** Requirements and then acceptance scenarios come before code. Names, flags and API shapes marked provisional are for the owner to settle.

**Intent.** Before Beta, give developers one stable way to install, create, publish and contribute packages and modules. Five features carry it. Each is a one-role prose story under a product's `requirements/features/` folder. [Planning and build rules](../AGENTS.md#plan-build-review)

## Features

| Feature | Intent | Shipped today | Smallest increments | Done when |
| --- | --- | --- | --- | --- |
| [neoc 040 Install a package by name](../crates/neoc/requirements/features/040-install-a-package-by-name.feature) | One command installs a Luau or native package. | `lute pkg install` plus hand aliases ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)). A native package is a per-target archive with a `.sha256`, fetched by README steps ([story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md), [guide](../_docs/native-modules/neoc.md)). `neoc build` seals aliases, packages and libraries ([`ntar.rs`](../crates/neoc/src/ntar.rs)) and the loader checks the ABI ([`neoc-native`](../crates/neoc-native/src/lib.rs)). | (1) `neoc install <name>` for a Luau package resolves the name, records the dependency in the existing manifest, installs the files and writes the `.luaurc` alias. (2) The same for a native package, which also fetches this target's archive, verifies its checksum and ABI and places the library where the alias points. The install method is an implementation choice. | From an empty project, one Luau and one native install are followed by `neoc run`, and `neoc build` seals the result, on each supported target. Hand-written aliases and existing projects keep working. |
| [neoc 041 Author a package](../crates/neoc/requirements/features/041-author-a-package.feature) | Start any package kind from `neoc init` and release a new external native package from the public template. | `neoc init` writes `app`, `luau-lib`, `rust-lib` and `app-rust` ([design 003](../crates/neoc/requirements/designs/003-neoc-init.md), [story 012](../crates/neoc/requirements/stories/012-start-a-project.md), [decision 013](../crates/neoc/requirements/decisions/013-offer-four-project-kinds.md)). The native contract is [design 004](../crates/neoc/requirements/designs/004-native-module-contract.md) and [`neoc-module`](../crates/neoc-module/README.md). The [public template](https://github.com/flying-dice/neoc-module-template), the module kit and [`native-module-release.yml`](../.github/workflows/native-module-release.yml) are the release path. | (1) `neoc init` asks Luau or native. A native choice then offers a Rust Cargo project (today's `rust-lib`) or an experimental Zig project. Existing `--kind` values, including `app` and `app-rust`, keep working. (2) The Zig template implements the exports and ABI string the loader checks ([`neoc-native`](../crates/neoc-native/src/lib.rs), [`neoc-abi`](../crates/neoc-abi/src/lib.rs), [`build.rs`](../crates/neoc/build.rs)). (3) The public template and its docs follow the documented contract. | The Rust and Zig projects each build, pass `neoc module check` and load with a grant. Zig is shown on one developer platform, or its blocker is recorded as the result. A fixture made from the public template is released by the existing workflow and installed with neoc 040. |
| [neocloud 041 Install by name](../crates/neocloud/requirements/features/041-install-by-name.feature) | One command and API install a neoc package or a published app. | Catalogue install from releases and held releases ([story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md)). Sealed `.app.ntar` admission and per-library grants ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)). Routes in [`router.rs`](../crates/neocloud/crates/api/src/router.rs), [`apps.rs`](../crates/neocloud/crates/api/src/apps.rs), [`auth.rs`](../crates/neocloud/crates/api/src/auth.rs) and [`ops.rs`](../crates/neocloud/crates/api/src/ops.rs). | (1) `neocloud install <name>` and an authenticated API route add a published app from its release source, as story 015 does. (2) The same command and route add a Luau or native package to an app. The client resolves with the neoc 040 resolver and seals an `.app.ntar`, which the node admits through the existing deploy path. | The CLI and API give the same result for a published app, a Luau package and a native package. A native library loads after its name is granted. A failed install leaves the live revision and its grants in place. |
| [neocloud 043 Develop and publish an app](../crates/neocloud/requirements/features/043-develop-and-publish-an-app.feature) | Scaffold, run locally, edit and release an app. | `neocloud init <dir>` writes the `hello` template ([story 009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md), [`init.rs`](../crates/neocloud/src/init.rs)). `neocloud dev` starts a local node, deploys, redeploys on save, streams logs and grants what the app declares ([story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md), [`dev.rs`](../crates/neocloud/src/dev.rs)), and with no argument uses the current directory when it holds `main.luau`. Release archives and sync are in [decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md) and the [catalogue README](../crates/neocloud/README.md#the-catalog-apps-from-release-archives). | (1) `neocloud run` in an app's directory starts a local node with that app running, reusing `dev`. (2) Author steps from `init` to a release use the existing archive and release flow. | A fresh `neocloud init` app runs under `neocloud run`, and a saved edit appears through the existing redeploy. A release of the app is installed by name through neocloud 041. |
| [neoc 044 Contribute a built-in module](../crates/neoc/requirements/features/044-contribute-a-built-in-module.feature), covering neoc and neocloud | A contributor adds a built-in module by following a template. | neoc has a `neoc-vm-std` or `neoc-vm-lib-<m>` crate with `#[mlua_ir::module("@neoc/<m>")]`, linked by a `pub use` in [`modules/mod.rs`](../crates/neoc-vm/src/modules/mod.rs) ([short loops](../AGENTS.md#short-change--test-loops), [design 006](../crates/neoc/requirements/designs/006-built-in-module-catalogue.md)). neocloud has a file in [`sandbox/src/modules`](../crates/neocloud/crates/sandbox/src/modules/mod.rs) and an entry in the offered catalogue ([`apis.rs`](../crates/neocloud/crates/domain/src/apis.rs), [decision 041](../crates/neocloud/requirements/decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)). | (1) A repository skeleton and checklist for neoc. (2) The same for neocloud. Each matches today's registration and adds no CLI. | Following each checklist adds a throwaway module that loads when granted and is refused without the grant, under the runtime's existing rules ([neoc decision 002](../crates/neoc/requirements/decisions/002-deny-modules-by-default.md), [neocloud decision 011](../crates/neocloud/requirements/decisions/011-deny-every-module-by-default.md)). |

The in-tree feature lives under neoc and covers both runtimes. neocloud keeps its IDs 041 and 043.

## Commands and contracts

| Defined by the product owner | Provisional |
| --- | --- |
| `neoc install <name>` and the `.luaurc` alias it writes. | Name and version syntax. |
| `neoc init` asks Luau or native, then Rust or Zig for native. | Prompt wording, a Zig flag or kind name. |
| `neocloud install <name>` and an authenticated API behind it. | Flags for the app, its name and grants. API route, payload and answer. |
| `neocloud init` and `neocloud run` from the app's directory. | Whether `run` is an alias of `dev`. |

## Audit of the first ten stories

| Original story | Outcome | Scope removed from the earlier story or plan |
| --- | --- | --- |
| neoc 040 Install a package by name | Kept as neoc 040. | `--locked` and `--offline` flags, lockfile format, alias-conflict reporting, managed-alias records. |
| neoc 041 Create a package | Merged into neoc 041. | None. |
| neoc 042 Publish and consume a native package | Merged into neoc 041 as its done check. | None. |
| neoc 043 Create a native package with Zig | Merged into neoc 041 as the Zig template. | Reproducible-build comparison, the sealed-neocloud claim for Zig. |
| neoc 044 Add a built-in module to neoc | Kept as neoc 044, the neoc case. | None. |
| neocloud 041 Install an app dependency by name | Merged into neocloud 041. | Plan and apply protocol, node-side build from registered source. |
| neocloud 042 Install a catalogue app by name | Merged into neocloud 041. | Duplicate-name conflict and update rules beyond the catalogue's. |
| neocloud 043 Run an app locally | Merged into neocloud 043. | Last-healthy-revision and restart guarantees, extra grant reporting. |
| neocloud 044 Publish a neocloud app | Merged into neocloud 043. | None. |
| neocloud 045 Add a built-in module to neocloud | Merged into neoc 044 as the neocloud case. | The app-isolation test. |

The plan also leaves out performance claims, offline vendoring, byte-for-byte reproducibility, index governance, a package publisher and permission or UI redesign.

## Implementation constraints

These hold today and the work keeps them true.

- **Targets.** Native packages install on Linux x64, Linux arm64 and macOS arm64. On Windows only Luau packages install, and [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md) words the native refusal ([decision 009](../crates/neoc/requirements/decisions/009-support-native-modules-on-linux-and-macos-only.md)). Intel Macs are unsupported ([decision 039](../crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)).
- **Grants.** Installing grants nothing. A native library loads after its name is granted ([decision 021](../crates/neoc/requirements/decisions/021-native-grants-record-the-name-only.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)), and held releases behave as today.
- **Serving node.** The node serves and admits sealed archives. Dependencies are resolved and sealed by the client when an app is built ([decision 041](../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)).
- **Sealed app-local libraries.** A native library reaches neocloud inside the app's own `.app.ntar` ([decision 040](../crates/neocloud/requirements/decisions/040-native-modules-travel-only-in-an-apps-ntar.md)). A folder, zip or tarball that carries one is still refused.
- **Release sync and local folders.** Catalogue release sync takes the package forms and no sealed `.app.ntar` ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md)), and a local folder run carries no native library. The app release is verified with a stock app, and native dependencies are verified through sealed deploy.
- **Existing projects.** `lute pkg install` projects, hand-written aliases, `neoc.json` allow lists and `neoc init --kind` values keep working. A failed `neoc install` leaves a working project working, and a failed `neocloud install` leaves the live revision serving.
- **Seams.** Name lookup, CLI and API parity under the same authentication, targeting an app, sealing and deploy compatibility, and the existing permissions. One resolver serves both products.

## Requirements to settle before code

- **Conflict.** Update [decision 041](../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md) and the Aliases section of [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md) to cover fetching and writing aliases at install time. The shipped sealer uses local installed inputs. Clarify how named install fits the locked-native-fetch allowance in [decision 023](../crates/neoc/requirements/decisions/023-neoc-works-offline-and-needs-no-toolchain.md), and preserve offline execution.
- **Update.** [Story 012](../crates/neoc/requirements/stories/012-start-a-project.md) and [design 003](../crates/neoc/requirements/designs/003-neoc-init.md) for the init choice. The deferred items of [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md) that install needs. neocloud [design 002](../crates/neocloud/requirements/designs/002-control-api-and-mcp.md) for the install route and [design 009](../crates/neocloud/requirements/designs/009-command-line-and-node-settings.md) for `run`.
- **Stories and guides.** One story per feature under the IDs above, listed in both indexes, with scenarios in each runner's home afterwards. Revise [`_docs/packages`](../_docs/packages/neoc.md) and [`_docs/native-modules`](../_docs/native-modules/neoc.md) with a dated journal entry for the Zig result.

## Open decisions

1. **Name lookup.** How a package name resolves to its source, kind and per-target artifacts, and how an app name resolves to the existing catalogue release source and asset pattern.
2. **How the client uses sealing and admission.** Where the app's source comes from, and what the install API takes and returns. The client seals and the node admits, as decision 041 and design 009 set out.
3. **A name shared by a package and an app.** How `neocloud install` chooses.
4. **Zig.** Whether the loader's exports and ABI string can be implemented in Zig, possibly with a narrow shim. A blocker is a recorded result.
5. **Skeleton location.** Where each runtime's skeleton and checklist live.

## Sequence

neoc 040 comes first. The authoring slices of neoc 041, the `run` slice of neocloud 043 and neoc 044 can start independently. The published-package proof in neoc 041 waits for neoc 040. neocloud 041 reuses the neoc 040 resolver, and the installable-app proof in neocloud 043 waits for neocloud 041.

One branch, `plan/package-management-and-creation`, one draft pull request against `main`. This file and the five feature files are the whole of it. Later slices name their feature and update this file as evidence arrives.
