# Package management and creation

**Planning draft, 10 December 2026.** Requirements and then acceptance scenarios come before code. Names, flags and API shapes marked provisional are for the owner to settle.

**Intent.** Before Beta, give developers one stable way to install, create, publish and contribute packages and modules. Five features carry it. The product `features/` folders hold the executable BDD scenarios, with linked acceptance criteria under `requirements/stories/`. [Planning and build rules](../AGENTS.md#plan-build-review)

## Features

| Feature | Intent | Shipped today | Smallest increments | Done when |
| --- | --- | --- | --- | --- |
| [neoc 040 Install a package by name](../crates/neoc/features/040-install-a-package-by-name.feature) | One command installs a Luau or native package. | `lute pkg install` plus hand aliases ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)). A native package is a per-target archive with a `.sha256`, fetched by README steps ([story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md), [guide](../_docs/native-modules/neoc.md)). `neoc build` seals aliases, packages and libraries ([`ntar.rs`](../crates/neoc/src/ntar.rs)) and the loader checks the ABI ([`neoc-native`](../crates/neoc-native/src/lib.rs)). | (1) `neoc install <name>` for a Luau package resolves the name, records the dependency in the existing manifest, installs the files and writes the `.luaurc` alias. (2) The same for a native package, which also fetches this target's archive, verifies its checksum and ABI and places the library where the alias points. The install method is an implementation choice. | From an empty project, one Luau and one native install are followed by `neoc run`, and `neoc build` seals the result, on each supported target. Hand-written aliases and existing projects keep working. |
| [neoc 041 Author a package](../crates/neoc/features/041-author-a-package.feature) | An npm-like author journey. Start any package kind from `neoc init`, share it to GitHub and publish an installable version, using the public template for native packages. | `neoc init` writes `app`, `luau-lib`, `rust-lib` and `app-rust` ([design 003](../crates/neoc/requirements/designs/003-neoc-init.md), [story 012](../crates/neoc/requirements/stories/012-start-a-project.md), [decision 013](../crates/neoc/requirements/decisions/013-offer-four-project-kinds.md)). The native contract is [design 004](../crates/neoc/requirements/designs/004-native-module-contract.md) and [`neoc-module`](../crates/neoc-module/README.md). The [public template](https://github.com/flying-dice/neoc-module-template), the module kit and [`native-module-release.yml`](../.github/workflows/native-module-release.yml) are the release path. On a `v<version>` tag the workflow publishes per-target archives to the GitHub Release with their checksums. Each archive contains the library, its manifest and types. A Luau package installs from a tagged source revision ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md)). | (1) `neoc init` asks Luau or native. A native choice generates the existing Rust Cargo project (today's `rust-lib`). Existing `--kind` values, including `app` and `app-rust`, keep working. (2) The public template and its docs follow the documented contract. (3) Provisional `neoc github share` puts the initialized project's source on the chosen GitHub repository and reuses an existing one. (4) Provisional `neoc github publish <version>` makes a versioned GitHub Release that neoc 040 installs by name, by driving the existing release conventions. | The Rust project builds, passes `neoc module check` and loads with a grant. A fresh Luau package and a fresh native package, each shared and published through the GitHub commands, install through the shared package installation proof of neoc 040. The native release carries validated binaries, checksums, manifests and types under the existing artifact contract. |
| [neocloud 041 Install by name](../crates/neocloud/features/041-install-by-name.feature) | One command and API install a neoc package or a published app. | Catalogue install from releases and held releases ([story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md)). Sealed `.app.ntar` admission and per-library grants ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)). Routes in [`router.rs`](../crates/neocloud/crates/api/src/router.rs), [`apps.rs`](../crates/neocloud/crates/api/src/apps.rs), [`auth.rs`](../crates/neocloud/crates/api/src/auth.rs) and [`ops.rs`](../crates/neocloud/crates/api/src/ops.rs). | (1) `neocloud install <name>` and an authenticated API route add a published app from its release source, as story 015 does. (2) The same command and route add a Luau or native package to an app. The client resolves with the neoc 040 resolver and seals an `.app.ntar`, which the node admits through the existing deploy path. | The CLI and API give the same result for a published app, a Luau package and a native package. A native library loads after its name is granted. A failed install leaves the live revision and its grants in place. |
| [neocloud 043 Develop and publish an app](../crates/neocloud/features/043-develop-and-publish-an-app.feature) | Scaffold, run locally, edit and release an app. | `neocloud init <dir>` writes the `hello` template ([story 009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md), [`init.rs`](../crates/neocloud/src/init.rs)). `neocloud dev` starts a local node, deploys, redeploys on save, streams logs and grants what the app declares ([story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md), [`dev.rs`](../crates/neocloud/src/dev.rs)), and with no argument uses the current directory when it holds `main.luau`. Release archives and sync are in [decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md) and the [catalogue README](../crates/neocloud/README.md#the-catalog-apps-from-release-archives). | (1) Validate and document the existing development loop. `neocloud init <dir>`, then from the generated app directory `neocloud dev` starts the local node and watches and redeploys on save, as today. (2) Author steps from `init` to a release use the existing archive and release flow. | A fresh `neocloud init` app runs under `neocloud dev` from its directory, and a saved edit appears through the existing redeploy. A release of the app is installed by name through neocloud 041. |
| [neoc 044 Contribute a built-in module](../crates/neoc/features/044-contribute-a-built-in-module.feature), covering neoc and neocloud | A contributor adds a built-in module by following a template. | neoc has a `neoc-vm-std` or `neoc-vm-lib-<m>` crate with `#[mlua_ir::module("@neoc/<m>")]`, linked by a `pub use` in [`modules/mod.rs`](../crates/neoc-vm/src/modules/mod.rs) ([short loops](../AGENTS.md#short-change--test-loops), [design 006](../crates/neoc/requirements/designs/006-built-in-module-catalogue.md)). neocloud has a file in [`sandbox/src/modules`](../crates/neocloud/crates/sandbox/src/modules/mod.rs) and an entry in the offered catalogue ([`apis.rs`](../crates/neocloud/crates/domain/src/apis.rs), [decision 041](../crates/neocloud/requirements/decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)). | (1) A repository skeleton and checklist for neoc. (2) The same for neocloud. Each matches today's registration and adds no CLI. | Following each checklist adds a throwaway module that loads when granted and is refused without the grant, under the runtime's existing rules ([neoc decision 002](../crates/neoc/requirements/decisions/002-deny-modules-by-default.md), [neocloud decision 011](../crates/neocloud/requirements/decisions/011-deny-every-module-by-default.md)). |

The in-tree feature lives under neoc and covers both runtimes. neocloud keeps its IDs 041 and 043.

## Commands and contracts

| Defined by the product owner | Provisional |
| --- | --- |
| `neoc install <name>` and the `.luaurc` alias it writes. | Name and version syntax. |
| `neoc init` offers Luau and native packages. The native option generates the existing Rust/Cargo project. | Prompt wording. |
| GitHub-specific author commands live under `neoc github`. | Names `share` and `publish <version>`. Whether publish and release are one action or two. Authentication, version input and repository selection. |
| `neocloud install <name>` and an authenticated API behind it. | Flags for the app, its name and grants. API route, payload and answer. |
| `neocloud init`, then `neocloud dev` from the app's directory, both as they ship today. | None. |

## Audit of the first ten stories

| Original story | Outcome | Scope removed from the earlier story or plan |
| --- | --- | --- |
| neoc 040 Install a package by name | Kept as neoc 040. | `--locked` and `--offline` flags, lockfile format, alias-conflict reporting, managed-alias records. |
| neoc 041 Create a package | Merged into neoc 041. | None. |
| neoc 042 Publish and consume a native package | Merged into neoc 041 as its done check. | None. |
| Former neoc 043 | Removed from this milestone. | An additional native project kind and its comparison claims. |
| neoc 044 Add a built-in module to neoc | Kept as neoc 044, the neoc case. | None. |
| neocloud 041 Install an app dependency by name | Merged into neocloud 041. | Plan and apply protocol, node-side build from registered source. |
| neocloud 042 Install a catalogue app by name | Merged into neocloud 041. | Duplicate-name conflict and update rules beyond the catalogue's. |
| neocloud 043 Run an app locally | Merged into neocloud 043. | Last-healthy-revision and restart guarantees, extra grant reporting. |
| neocloud 044 Publish a neocloud app | Merged into neocloud 043. | None. |
| neocloud 045 Add a built-in module to neocloud | Merged into neoc 044 as the neocloud case. | The app-isolation test. |

The plan also leaves out performance claims, offline vendoring, byte-for-byte reproducibility, index governance, a neoc-owned registry and permission or UI redesign.

## GitHub author commands

GitHub is the first hosting integration. The package manifest, source and native artifacts keep their existing formats, and named installs use the same resolver across hosts.

- `neoc github share` is the proposed command to put the project's source on the author's chosen GitHub repository. It can create a repository or use one the author selects.
- `neoc github publish <version>` is the proposed command to make a versioned GitHub Release. The author-facing flow is the same for Luau and native packages. Each release identifies the tagged source revision. A native release also carries the compiled artifacts under the existing target, ABI, checksum, manifest and types contract. The release is ready when the validated archives and checksums are attached. The end-to-end check installs each released package by name through neoc 040.
- **Native compilation.** The publish flow shells out to `cargo build --release` to compile the shared library. The neoc release flow handles version and tag selection, any commits or pushes, release creation and artifact uploads. The release design will choose the build location, target strategy and commit and push policy. The existing template workflow is a candidate for building release artifacts in CI.
- The GitHub commands publish neoc packages without using `cargo publish` or publishing to crates.io.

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
- **Cargo exception.** Reconcile [decision 008](../crates/neoc/requirements/decisions/008-never-run-cargo.md) and [decision 023](../crates/neoc/requirements/decisions/023-neoc-works-offline-and-needs-no-toolchain.md) with an exception limited to the explicit native publish step. `neoc init`, `neoc run`, `neoc build` and `neoc install` keep their existing toolchain requirements.
- **Publisher wording.** Clarify the scope of the GitHub commands against the deferred publisher work in [decision 041](../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md) (native package and Not done), the deferred-publisher notes in [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md), and the deferred publisher notes in [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md).
- **Update.** [Story 012](../crates/neoc/requirements/stories/012-start-a-project.md) and [design 003](../crates/neoc/requirements/designs/003-neoc-init.md) for the init choice. The deferred items of [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md) that install needs. neocloud [design 002](../crates/neocloud/requirements/designs/002-control-api-and-mcp.md) for the install route.
- **Stories and guides.** One story per feature under the IDs above, listed in both indexes, with scenarios in each runner's home afterwards. Revise [`_docs/packages`](../_docs/packages/neoc.md) and [`_docs/native-modules`](../_docs/native-modules/neoc.md).

## Open decisions

1. **Name lookup.** How a package name resolves to its source, kind and per-target artifacts, and how an app name resolves to the existing catalogue release source and asset pattern.
2. **How the client uses sealing and admission.** Where the app's source comes from, and what the install API takes and returns. The client seals and the node admits, as decision 041 and design 009 set out.
3. **A name shared by a package and an app.** How `neocloud install` chooses.
4. **Skeleton location.** Where each runtime's skeleton and checklist live.
5. **GitHub command shape.** Whether publish and release stay one versioned action, the final command names, how the author authenticates, whether the integration calls GitHub through its CLI or API, how the version is supplied and agrees with the manifest and tag, and how the repository is selected.

## BDD baseline

The draft uses the five executable feature files above and linked acceptance criteria. The neoc CLI scenarios run with cucumber-rs. The neocloud HTTP scenarios use Karate, and the two linked Luau specs cover the CLI dev loop and released applications.

Run the focused baseline from the repository root.

- `cargo test -p neoc --test features -- --tags "@story-040 or @story-041 or @story-044"`
- `crates/neocloud/features/run.sh crates/neocloud/features/041-install-by-name.feature crates/neocloud/features/043-develop-and-publish-an-app.feature`
- `scripts/lute.sh run spec/run.luau neocloud --file test_041 --file test_043`

The Linux baseline has 12 failing and three passing scenarios across the three runners. The existing package scaffolds, bundled app and dev reload are the three passes. Missing install commands and API, the GitHub command group, and module contribution templates are baseline failures. The GitHub release proof, successful app dependency installation and the module contributor build walkthrough need their remaining fixtures before those features can be called green.

## Sequence

neoc 040 comes first. The authoring slices of neoc 041, the init, dev and release validation of neocloud 043 and neoc 044 can start independently. The published-package proof in neoc 041 waits for neoc 040. neocloud 041 reuses the neoc 040 resolver, and the installable-app proof in neocloud 043 waits for neocloud 041.

One branch, `plan/package-management-and-creation`, one draft pull request against `main`. Establish the baseline with the executable scenarios before changing product code. Later slices name their feature and update this file as red scenarios turn green.
