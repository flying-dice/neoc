# Package management and creation

**Implementation record, 10 December 2026.** The table below preserves the starting point and acceptance bar for the five workflows. The [implementation decisions](#implementation-decisions) record their public interfaces.

**Intent.** Before Beta, give developers one stable way to install, create, publish and contribute packages and modules. Five features carry it. The product `features/` folders hold the executable BDD scenarios, with linked acceptance criteria under `requirements/stories/`. [Planning and build rules](../AGENTS.md#plan-build-review)

## Features

| Feature | Intent | Starting point | Implementation increments | Done when |
| --- | --- | --- | --- | --- |
| [neoc 040 Install a package by name](../crates/neoc/features/040-install-a-package-by-name.feature) | One command installs a Luau or native package. | `lute pkg install` plus hand aliases ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)). A native package is a per-target archive with a `.sha256`, fetched by README steps ([story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md), [guide](../_docs/native-modules/neoc.md)). `neoc build` seals aliases, packages and libraries ([`ntar.rs`](../crates/neoc/src/ntar.rs)) and the loader checks the ABI ([`neoc-native`](../crates/neoc-native/src/lib.rs)). | (1) `neoc install <name>` for a Luau package resolves the name, records the dependency in the existing manifest, installs the files and writes the `.luaurc` alias. (2) The same for a native package, which also fetches this target's archive, verifies its checksum and ABI and places the library where the alias points. The install method is an implementation choice. | From an empty project, one Luau and one native install are followed by `neoc run`, and `neoc build` seals the result, on each supported target. Hand-written aliases and existing projects keep working. |
| [neoc 041 Author a package](../crates/neoc/features/041-author-a-package.feature) | An npm-like author journey. Start any package kind from `neoc init`, share it to GitHub and publish an installable version, using the public template for native packages. | `neoc init` writes `app`, `luau-lib`, `rust-lib` and `app-rust` ([design 003](../crates/neoc/requirements/designs/003-neoc-init.md), [story 012](../crates/neoc/requirements/stories/012-start-a-project.md), [decision 013](../crates/neoc/requirements/decisions/013-offer-four-project-kinds.md)). The native contract is [design 004](../crates/neoc/requirements/designs/004-native-module-contract.md) and [`neoc-module`](../crates/neoc-module/README.md). The [public template](https://github.com/flying-dice/neoc-module-template), the module kit and [`native-module-release.yml`](../.github/workflows/native-module-release.yml) are the release path. On a `v<version>` tag the workflow publishes per-target archives to the GitHub Release with their checksums. Each archive contains the library, its manifest and types. A Luau package installs from a tagged source revision ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md)). | (1) `neoc init` asks Luau or native. A native choice generates the existing Rust Cargo project (today's `rust-lib`). Existing `--kind` values, including `app` and `app-rust`, keep working. (2) The public template and its docs follow the documented contract. (3) Provisional `neoc github share` puts the initialized project's source on the chosen GitHub repository and reuses an existing one. (4) Provisional `neoc github publish <version>` makes a versioned GitHub Release that neoc 040 installs by name, by driving the existing release conventions. | The Rust project builds, passes `neoc module check` and loads with a grant. A fresh Luau package and a fresh native package, each shared and published through the GitHub commands, install through the shared package installation proof of neoc 040. The native release carries validated binaries, checksums, manifests and types under the existing artifact contract. |
| [neocloud 041 Install by name](../crates/neocloud/features/041-install-by-name.feature) | One command and API install a neoc package or a published app. | Catalogue install from releases and held releases ([story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md)). Sealed `.app.ntar` admission and per-library grants ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)). Routes in [`router.rs`](../crates/neocloud/crates/api/src/router.rs), [`apps.rs`](../crates/neocloud/crates/api/src/apps.rs), [`auth.rs`](../crates/neocloud/crates/api/src/auth.rs) and [`ops.rs`](../crates/neocloud/crates/api/src/ops.rs). | (1) `neocloud install <name>` and an authenticated API route add a published app from its release source, as story 015 does. (2) The same command and route add a Luau or native package to an app. The client resolves with the neoc 040 resolver and seals an `.app.ntar`, which the node admits through the existing deploy path. | The CLI and API give the same result for a published app, a Luau package and a native package. A native library loads after its name is granted. A failed install leaves the live revision and its grants in place. |
| [neocloud 043 Develop and publish an app](../crates/neocloud/features/043-develop-and-publish-an-app.feature) | Scaffold, run locally, edit and release an app. | `neocloud init <dir>` writes the `hello` template ([story 009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md), [`init.rs`](../crates/neocloud/src/init.rs)). `neocloud dev` starts a local node, deploys, redeploys on save, streams logs and grants what the app declares ([story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md), [`dev.rs`](../crates/neocloud/src/dev.rs)), and with no argument uses the current directory when it holds `main.luau`. Release archives and sync are in [decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md) and the [catalogue README](../crates/neocloud/README.md#the-catalog-apps-from-release-archives). | (1) Validate and document the existing development loop. `neocloud init <dir>`, then from the generated app directory `neocloud dev` starts the local node and watches and redeploys on save, as today. (2) Author steps from `init` to a release use the existing archive and release flow. | A fresh `neocloud init` app runs under `neocloud dev` from its directory, and a saved edit appears through the existing redeploy. A release of the app is installed by name through neocloud 041. |
| [neoc 044 Contribute a built-in module](../crates/neoc/features/044-contribute-a-built-in-module.feature), covering neoc and neocloud | A contributor adds a built-in module by following a template. | neoc has a `neoc-vm-std` or `neoc-vm-lib-<m>` crate with `#[mlua_ir::module("@neoc/<m>")]`, linked by a `pub use` in [`modules/mod.rs`](../crates/neoc-vm/src/modules/mod.rs) ([short loops](../AGENTS.md#short-change--test-loops), [design 006](../crates/neoc/requirements/designs/006-built-in-module-catalogue.md)). neocloud has a file in [`sandbox/src/modules`](../crates/neocloud/crates/sandbox/src/modules/mod.rs) and an entry in the offered catalogue ([`apis.rs`](../crates/neocloud/crates/domain/src/apis.rs), [decision 041](../crates/neocloud/requirements/decisions/041-name-the-platform-modules-neocloud-and-offer-only-lute-digests.md)). | (1) A repository skeleton and checklist for neoc. (2) The same for neocloud. Each matches today's registration and adds no CLI. | Following each checklist adds a throwaway module that loads when granted and is refused without the grant, under the runtime's existing rules ([neoc decision 002](../crates/neoc/requirements/decisions/002-deny-modules-by-default.md), [neocloud decision 011](../crates/neocloud/requirements/decisions/011-deny-every-module-by-default.md)). |

The in-tree feature lives under neoc and covers both runtimes. neocloud keeps its IDs 041 and 043.

## Commands and contracts

| Operation | Public interface |
| --- | --- |
| Install a package in a project | `neoc install OWNER/REPO[@VERSION]` |
| Create a package | `neoc init DIR` at a terminal, or `--kind luau-lib` / `--kind rust-lib` |
| Share and publish | `neoc github share --repo OWNER/REPO`, then `neoc github publish VERSION` |
| Install a catalogue release | `neocloud install NAME`, or JSON `{"name":"NAME"}` to `POST /api/installs` |
| Add an app dependency | `neocloud install OWNER/REPO[@VERSION] --app APP [--dir DIR]` |
| Develop locally | `neocloud init DIR`, then `neocloud dev` inside the generated directory |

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

## Implementation constraints

These hold today and the work keeps them true.

- **Targets.** Native packages install on Linux x64, Linux arm64 and macOS arm64. On Windows only Luau packages install, and [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md) words the native refusal ([decision 009](../crates/neoc/requirements/decisions/009-support-native-modules-on-linux-and-macos-only.md)). Intel Macs are unsupported ([decision 039](../crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)).
- **Grants.** Installing grants nothing. A native library loads after its name is granted ([decision 021](../crates/neoc/requirements/decisions/021-native-grants-record-the-name-only.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)), and held releases behave as today.
- **Serving node.** The node serves and admits sealed archives. Dependencies are resolved and sealed by the client when an app is built ([decision 041](../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)).
- **Sealed app-local libraries.** A native library reaches neocloud inside the app's own `.app.ntar` ([decision 040](../crates/neocloud/requirements/decisions/040-native-modules-travel-only-in-an-apps-ntar.md)). A folder, zip or tarball that carries one is still refused.
- **Release sync and local folders.** Catalogue release sync takes the package forms and no sealed `.app.ntar` ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md)), and a local folder run carries no native library. The app release is verified with a stock app, and native dependencies are verified through sealed deploy.
- **Existing projects.** `lute pkg install` projects, hand-written aliases, `neoc.json` allow lists and `neoc init --kind` values keep working. A failed `neoc install` leaves a working project working, and a failed `neocloud install` leaves the live revision serving.
- **Seams.** Name lookup, CLI and API parity under the same authentication, targeting an app, sealing and deploy compatibility, and the existing permissions. One resolver serves both products.

## Implementation decisions

1. **Name lookup.** A public GitHub repository identifies a package. A version selects its tag, and an unversioned repository uses its latest release. The short fixture names `FlipbookBatteries` and `hyper` have pinned resolutions. The native release contract supplies the library, types, target and checksum. [Standalone install contract](../crates/neoc/requirements/stories/040-install-a-package-by-name.md)
2. **Source for a sealed revision.** The client uses the local app directory, queries the node target, installs with neoc and builds the sealed revision. An HTTP caller posts the same bytes to `/api/installs?app=APP&name=PACKAGE`. Admission preserves the operator's grants. [HTTP contract](../crates/neocloud/requirements/designs/002-control-api-and-mcp.md)
3. **Name collisions.** Without `--app`, a name selects the existing catalogue source. With `--app`, the name selects a package for the target app. [Cloud install contract](../crates/neocloud/requirements/stories/041-install-by-name.md)
4. **Contributing a built-in.** Each runtime owns a patch that links a throwaway module and an executable permission scenario. [neoc template](../crates/neoc/contributor-template/README.md) · [NeoCloud template](../crates/neocloud/contributor-template/README.md)
5. **Publishing.** The author commits the project and chooses a GitHub repository. Git pushes the shared commit and version tag. The authenticated GitHub CLI manages the release. The native workflow runs Cargo and validates the per-target assets. [Package author workflow](../crates/neoc/requirements/stories/041-author-a-package.md)

## BDD baseline

The initial red baseline used the five executable feature files above and linked acceptance criteria. The neoc CLI scenarios run with cucumber-rs. The neocloud HTTP scenarios use Karate, and the two linked Luau specs cover the CLI dev loop and released applications.

Run the focused baseline from the repository root.

- `cargo test -p neoc --test features -- --tags "@story-040 or @story-041 or @story-044"`
- `crates/neocloud/features/run.sh crates/neocloud/features/041-install-by-name.feature crates/neocloud/features/043-develop-and-publish-an-app.feature`
- `scripts/lute.sh run spec/run.luau neocloud --file test_041 --file test_043`

The original Linux baseline had 12 failing and three passing scenarios across the three runners. The existing package scaffolds, bundled app and dev reload were the three passes. Missing install commands, the API, the GitHub command group and contributor templates accounted for the failures. The baseline did not yet include the publish/install, sealed dependency and contributor walkthrough fixtures.

## Implementation evidence

| Feature | Acceptance evidence |
| --- | --- |
| neoc 040 | The released FlipbookBatteries and Hyper packages exercised install, require and seal on Linux x64. Windows x64 installed the Luau package and refused the native release. The [CLI scenarios](../crates/neoc/features/040-install-a-package-by-name.feature) also exercise offline reuse, computed aliases, a fresh scaffold's editor dependency, a bad checksum and a mismatched native entry point. The native Linux arm64 and macOS arm64 CI lanes exercise their target artifacts. |
| neoc 041 | The [author scenarios](../crates/neoc/features/041-author-a-package.feature) shared a real Git commit, published its tag, installed the version in a clean project and retried the publication. The native case built the tagged crate, ran the release workflow's packaging and verification steps and loaded the resulting library after a grant. The fixture runs one host per job and supplies release metadata for the other targets. It uses a local GitHub stand-in. |
| NeoCloud 041 and 043 | Five HTTP scenarios and six local CLI/API scenarios passed on Linux x64. They cover node authentication, catalogue install and approval, Luau and native dependency admission, unchanged revision and grants on failure, and the scaffold, edit, reload and published-app install loop. [Install spec](../spec/neocloud/test_041_install_by_name.luau) · [App author spec](../spec/neocloud/test_043_develop_and_publish_an_app.luau) |
| neoc 044 | Both templates were applied to a development checkout and built on Linux x64. The neoc script and NeoCloud handler each observed a permission refusal and then the greeting after a grant. [CLI scenario](../crates/neoc/contributor-template/greeting.feature) · [HTTP scenario](../crates/neocloud/contributor-template/greeting.feature) |

The [CI workflow](../.github/workflows/ci.yml) runs the local CLI scenarios as well as the stock binary tests and builds the contributor examples in its disposable checkout. The commands above select the five stock workflows. Each contributor guide gives its separate build command.

On Linux x64, LLVM measured 984 of 1,134 executable lines (86.77%) through the public interfaces and 483 of 1,134 (42.59%) through unit tests across the five new production files. The measurement used production code at `2a7b5d3a`. Both figures fall short of the 100% project gates. The 14 standalone install and author scenarios passed alongside the six NeoCloud CLI/API scenarios and five Karate scenarios. The native dependency fixture obtains the expected ABI from `neoc module abi`.

### Pre-Beta improvement sprint, 10 December 2026

| Workflow | Acceptance evidence |
| --- | --- |
| Install a dependency | A project can reuse an equivalent Loom GitHub pin, recover from a failed install and run a sealed Luau package with a transitive native dependency offline under its named grant. Tests preserve existing package bytes, aliases and grants through direct and transitive resolution failures. [Installer scenarios](../crates/neoc/features/040-install-a-package-by-name.feature) |
| Publish and retry | The CLI preserves existing drafts, validates release identity, checksums and native health on retry, and marks SemVer prereleases correctly. Native starters validate their SDK commit before writing files. The native prerelease preflight detects known official workflows that publish every tag as stable. [Author scenarios](../crates/neoc/features/041-author-a-package.feature) · [Prerelease behavior](../_docs/packages/log/2026-12-10-prerelease-discovery.md) |
| Update a live app | Two competing updates from the same revision produced one success and one conflict. The loser preserved the winner's app and grants. An update succeeded after an explicit rollback restored its expected base. Seven CLI/API scenarios and six HTTP scenarios passed. [Concurrency spec](../spec/neocloud/test_041_install_by_name.luau) |
| Trace the acceptance criteria | The validator linked 83 stories, 533 criteria, eight platform modules and 1,017 collected tests. Of the 75 criteria without a directly collected test, 45 point to separate checks, 23 to release or paired-reference evidence, five to documentation and two to deferred work in story 035. The collector's 21 tests passed. [Feature inventory](../crates/neocloud/benchmarks/features/README.md) |
| Run on stock Windows | The published v0.3.3 binary still requires MinGW's C++ DLL. A locally cross-compiled candidate passed the PE import check and ran a pure-Luau package with only Windows directories on PATH. A separate hosted dry run verified the release workflow on stock Windows. The published-asset criterion stays open until a corrected release ships. [Windows qualification](../_docs/packages/log/2026-12-10-windows-release-runtime.md) |

On Linux x64, the five package-management production files measured **1,099/1,248 lines (88.06%)** through public interfaces at `b8c31ce0` and **954/1,248 (76.44%)** through unit tests at `f30279d9`. The two commits have identical production code. The public measurement covered 22 standalone package scenarios, seven NeoCloud scenarios and six Karate scenarios. The unit run passed 168 tests with one pre-existing ignore. Both 100% targets remain open. The wider standalone run including contributor-template discovery passed all 24 scenarios and 254 steps. All 36 release-workflow checks passed with Python 3.11 and Cargo in the released v0.3.3 module kit.

### Public release qualification

The candidate published version 0.1.0 from freshly scaffolded Luau and Rust libraries to public GitHub repositories. Retrying at the same source revision preserved both releases. The native release kept all seven asset IDs and digests. Clean consumers installed the public packages by name. On Linux x64 the native package refused a call without its grant and returned `hello, customer` once granted. [Tagged commits, asset hashes and hosted runs](../_docs/packages/log/2026-12-10-public-package-release-qualification.md)

### Final package coverage

On Linux x64, two independent LLVM runs each covered all 1,275 executable lines and 158 functions across the five package-management files at `f3309356`. Each run used fresh counters and the same source revision. The CLI and HTTP run reached 94.06% of regions and the unit run reached 94.00%. The project gates measure executable lines. [Measurements and reproduction procedure](https://github.com/flying-dice/neoc/pull/131#issuecomment-7588401448)

| Production file | CLI and HTTP lines | Unit lines |
| --- | ---: | ---: |
| `neoc/src/github.rs` | 490/490 | 490/490 |
| `neoc/src/install.rs` | 133/133 | 133/133 |
| `neoc/src/install/project.rs` | 243/243 | 243/243 |
| `neoc/src/install/source.rs` | 363/363 | 363/363 |
| `neocloud/src/install.rs` | 46/46 | 46/46 |

The public run passed 82 standalone scenarios, six additional Linux filesystem-failure scenarios, seven NeoCloud CLI/API cases and six Karate HTTP scenarios. The unit run passed 180 tests across the ordinary suites plus a separately invoked recovery test. The dedicated test made the operating system refuse the lock or individual filesystem operations and checked the resulting files. An editor-held file supplied the separate Windows rollback check. [Recovery cases](../crates/neoc/tests/qualification/040-install-filesystem-faults.feature) · [Restoring retained settings](../_docs/packages/log/2026-12-10-recover-after-filesystem-errors.md)
