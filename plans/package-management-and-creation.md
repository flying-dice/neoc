# Package management and creation

**Planning draft, 10 December 2026.** The plan is led by ten story-level features, linked below, that say what a person sees from outside. Each work package realises one or more of them. The features have no scenarios yet: requirements, then executable scenarios, come before the code in later slices of this draft pull request. Requirement numbers and API shapes are proposals until then.

**Ownership.** Authors create Luau and native packages with neoc, including Rust Cargo projects and experimental Zig, and publish them through the release workflow. neocloud authors create apps with `neocloud init` and publish them as releases that operators install by name. `neocloud install` adds either package kind to an app and installs published apps.

**Priority.** After Alpha and before the Beta UI work, stabilise how developers install, create and publish packages. The installer handles aliases. The milestone focuses on repeatable builds, compatibility and recovery.

## Features

Each feature is a user story in Gherkin, under `crates/<product>/requirements/features/`, with matching reserved numbers across the two products. They are prose beside the requirements, outside the runners and the CI selector's runtime paths. Work packages (WP) are below; gates are in [Gates](#gates).

| Feature | Current surface it changes | Realised by |
| --- | --- | --- |
| [neoc 040 Install a package by name](../crates/neoc/requirements/features/040-install-a-package-by-name.feature) | `lute pkg install` and hand aliases ([story 038](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md)), the [sealer](../crates/neoc/src/ntar.rs) | WP2, WP3 |
| [neoc 041 Create a package](../crates/neoc/requirements/features/041-create-a-package.feature) | `neoc init` ([design 003](../crates/neoc/requirements/designs/003-neoc-init.md), [story 012](../crates/neoc/requirements/stories/012-start-a-project.md)); Rust writes a Cargo project, and Zig stays experimental under WP5 | WP4 |
| [neoc 042 Publish and consume a native package](../crates/neoc/requirements/features/042-publish-and-consume-a-native-package.feature) | [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md), [`neoc-native`](../crates/neoc-native/src/lib.rs), the public module template | WP1, then WP9 |
| [neoc 043 Create a native package with Zig](../crates/neoc/requirements/features/043-create-a-native-package-with-zig.feature) | The loader's exports and ABI check ([`neoc-native`](../crates/neoc-native/src/lib.rs), [`build.rs`](../crates/neoc/build.rs)) | WP5 |
| [neoc 044 Add a built-in module to neoc](../crates/neoc/requirements/features/044-add-a-built-in-module-to-neoc.feature) | `neoc-vm-std` and `neoc-vm-lib-*` crates ([short loops](../AGENTS.md#short-change--test-loops)) | WP10 |
| [neocloud 041 Install an app dependency by name](../crates/neocloud/requirements/features/041-install-an-app-dependency-by-name.feature) | Deploy, auth and admission paths ([`router.rs`](../crates/neocloud/crates/api/src/router.rs), [`apps.rs`](../crates/neocloud/crates/api/src/apps.rs), [`ops.rs`](../crates/neocloud/crates/api/src/ops.rs), [story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md)); a neoc package, either kind, added to one app | WP8, after WP3 |
| [neocloud 042 Install a catalogue app by name](../crates/neocloud/requirements/features/042-install-a-catalogue-app-by-name.feature) | [Story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md); installs what neocloud 044 publishes | WP8 |
| [neocloud 043 Run an app locally](../crates/neocloud/requirements/features/043-run-an-app-locally.feature) | `neocloud init` creates an app and `dev` runs it on a local node ([story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md), [009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md), [`dev.rs`](../crates/neocloud/src/dev.rs)) | WP7 |
| [neocloud 044 Publish a neocloud app](../crates/neocloud/requirements/features/044-publish-a-neocloud-app.feature) | The existing release format and flow ([decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md), [story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [016](../crates/neocloud/requirements/stories/016-keep-an-app-in-step-with-its-releases.md), [story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md)) | WP6, then WP8 for the named install |
| [neocloud 045 Add a built-in module to neocloud](../crates/neocloud/requirements/features/045-add-a-built-in-module-to-neocloud.feature) | App-scoped `@neocloud/*` APIs in the node | WP10 |

Add targeted acceptance checks before implementing each story. For Gherkin checks, move the same file into `crates/<product>/features/`, update its links and add the runner's story and criterion tags. neoc checks run through cucumber-rs against the built binary. neocloud HTTP checks run in Karate. For neocloud CLI-only stories, keep the feature here and link its checks in `spec/neocloud`. The neocloud install stories verify the same outcome through both the CLI and API. [Planning and build rules](../AGENTS.md#plan-build-review)

The final demonstration starts with a clean, dependency-free app from `neocloud init`. Run it locally with `neocloud run`, edit and save, then deploy and publish it through the existing release flow. Install the same release by name through the CLI and API using fresh app names. Verify by-name installs of Luau and native neoc dependencies separately through sealed app admission in WP8 and WP9. Run the demonstration after WP6, WP7 and WP8.

## Terms

| Term | Meaning |
| --- | --- |
| package | A neoc package, an installable dependency chosen by name. Kinds are `luau` and `native`. The user never has to know the kind. |
| app | A runnable project created by `neocloud init <app>`. An author publishes it as a release in the existing catalogue format and an operator installs it by name. |
| package directory | Where installed files sit (`Packages/<name>@<rev>`, `native/`). |
| manifest | What a project or package declares (`loom.config.luau` today). |
| resolver namespace | The package names and aliases resolved by `require`. |
| lockfile | The exact revisions, digests, targets and ABI an install uses. |
| native built-in | A module linked into a runtime, such as `@neoc/*` in neoc or an app-scoped `@neocloud/*` API in neocloud. |

## Shipped baseline

- `lute pkg install` plus hand-written aliases installs Luau packages and their transitive dependencies. `neoc run` uses installed files and aliases. `neoc build` checks the installed dependency tree against `loom.lock.luau` when present before sealing the app. [Package story](../crates/neoc/requirements/stories/038-install-a-published-luau-package.md) · [Sealer](../crates/neoc/src/ntar.rs)
- Native packages ship as per-target archives with a checksum and an ABI string, are granted by library name, and are checked by the loader's preflight ([`neoc-native`](../crates/neoc-native/src/lib.rs), with [`neoc-abi`](../crates/neoc-abi/src/lib.rs) as the descriptor) ([story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md), [guide](../_docs/native-modules/neoc.md)).
- `neoc init` writes `app`, `luau-lib`, `rust-lib` and `app-rust` ([design 003](../crates/neoc/requirements/designs/003-neoc-init.md)). `neocloud init`, `dev` and `deploy` exist ([design 009](../crates/neocloud/requirements/designs/009-command-line-and-node-settings.md), [dev source](../crates/neocloud/src/dev.rs)).
- neocloud installs catalogue apps from releases ([story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md)) and holds releases that ask for more modules ([decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md)). Its deploy and auth paths are in [`router.rs`](../crates/neocloud/crates/api/src/router.rs), [`apps.rs`](../crates/neocloud/crates/api/src/apps.rs), [`auth.rs`](../crates/neocloud/crates/api/src/auth.rs) and [`ops.rs`](../crates/neocloud/crates/api/src/ops.rs). A sealed `.app.ntar` is admitted before it runs ([story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md), [decision 042](../crates/neocloud/requirements/decisions/042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md)).
- The [package-manager prototype](https://github.com/flying-dice/neoc-package-manager-poc) provides a Python reference and executable scenarios for the proposed name resolver and installer. This plan brings those behaviours into the product CLI and adds the neocloud install API, the `run` entry point and the Zig template.
- The public [neoc-module-template](https://github.com/flying-dice/neoc-module-template) pins v0.3.3 in its files, while its repository description still says v0.2.0.

## Supported targets and the first index slice

The planned native targets are Linux x64, Linux arm64 and macOS arm64. On Windows, Luau source packages are supported and native installs return the platform error ([decision 009](../crates/neoc/requirements/decisions/009-support-native-modules-on-linux-and-macos-only.md)). Intel Macs are unsupported ([decision 039](../crates/neoc/requirements/decisions/039-intel-macs-are-not-supported.md)).

| Inventory entry | Role |
| --- | --- |
| [rc](https://github.com/flying-dice/neoc-rc), pinned by full commit SHA while untagged | Luau install and default `@rc` on Windows. Its published manifest declares [simd_json v0.1.0](https://github.com/flying-dice/neoc-vnd-simd-json/releases/tag/v0.1.0) as a source dependency. Only `@rc/simd` needs the native binary. Settle how the index represents that optional dependency in WP2. |
| [FlipbookBatteries v0.9.0](https://github.com/flipbook-labs/flipbook-batteries/releases/tag/v0.9.0) | Published Luau package for the transitive dependency and compatibility checks already exercised in Alpha A2. |
| [Hyper v0.1.1](https://github.com/flying-dice/neoc-vnd-hyper/releases/tag/v0.1.1) | Release archives and checksums for the three native targets in scope. |
| [Hyper v0.1.0](https://github.com/flying-dice/neoc-vnd-hyper/releases/tag/v0.1.0) | Linux x64-only release for verifying the missing-target error on arm64 and macOS. |

## Proposed surface

**Decided** means the user asked for it. **Validate** means a detail to settle in the named work package.

| Command | Intent | Status |
| --- | --- | --- |
| `neoc install hyper@0.1.1` | Install a package by name and update the manifest, lock, installed files and alias. Kind comes from the index. | The command is decided. Settle name and version syntax in WP2. |
| `neoc install` / `neoc install --locked` | Reproduce the lock. `--locked` fails on drift. Fetches missing inputs at their exact locked revisions. `--offline` requires every input to be cached or vendored. | Validate (WP3) |
| `neoc init [dir]` | Choose an app, Luau package or native package. The native option prompts for Rust, which writes a Cargo project, or experimental Zig, which stays subject to WP5. `--kind` values keep working. | The flow is decided. Validate flags in WP4. |
| `neocloud init <app>` | Create a runnable app from the template. | Decided |
| Publish a neocloud app | The author publishes the release archive through the existing release flow and an operator installs it by name. | Decided to reuse the existing flow. Check the format in WP6. |
| `neocloud run` | Start a local node with the app from the app project running, print URLs and logs, and redeploy on save. | Decided (WP7) |
| `neocloud install <name> [--app <name>] [--as <name>] [--grant <module>]` | Both neoc package kinds as an app dependency, and a published app, same command, by name. | The command is decided. Settle its contract in WP8. |
| `POST /api/installs` (plan and apply) | Proposed authenticated API shared by the CLI and direct API clients. | Validate (WP8) |

## Requirements to update before code

Numbers are proposals. Pages follow the house planning and build rules in [AGENTS.md](../AGENTS.md#plan-build-review).

| File | Change |
| --- | --- |
| `crates/neoc/requirements/index.md`, [story 012](../crates/neoc/requirements/stories/012-start-a-project.md), [design 003](../crates/neoc/requirements/designs/003-neoc-init.md) | Index the new pages and update the init and install flows. |
| neoc stories 040 to 044 and neocloud stories 041 to 045 (044 is publish an app), numbered to match the [features](#features) | Acceptance criteria from the work packages. Each feature links its story once it exists. |
| neoc designs 010 (package model, index, lock) and 011 (package generator, Rust and experimental Zig), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md) and [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md) | Create the two designs and revise the existing pages to cover named installs and sealed builds. |
| neoc decisions 042 (index and source trust), 043 (Zig experimental scope) | Record choices and gates. |
| `crates/neocloud/requirements/index.md`, [design 002](../crates/neocloud/requirements/designs/002-control-api-and-mcp.md), stories 041 (attach a package to an app), 042 (install a catalogue app by name), 043 (run an app locally), [story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md) and [009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md) | New and amended pages. |
| neocloud design 012 (install API) and decision 043 (install contract) | Record the target, adapter and build contract for G2. |
| neocloud story 044 (publish an app), [story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md), [016](../crates/neocloud/requirements/stories/016-keep-an-app-in-step-with-its-releases.md) and [decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md) | Write story 044 against the existing release format. Amend the others only if WP6 finds a gap. |
| The ten [features](#features), `spec/neoc/` and `spec/neocloud/` | Stories exist. Scenarios and black-box checks are added per work package before code. |
| `_docs/packages/`, `_docs/native-modules/`, `_docs/README.md` | Revise guides and add dated `log/` entries for the Zig result and the trust model. |
| neoc story 044, neocloud story 045 and a design (WP10) | Requirements for `@neoc/*` and `@neocloud/*` creation. |

## Work packages, in dependency order

### WP0 — Requirements and contracts (docs only)
Write the requirements and initial checks listed above. Settle the neocloud contract (G2), including where an app is sealed when dependencies change.
**Done when:** the vault link check passes, the ten story-level features exist (this draft), each work package's scenarios are specified before its code, and G0 and G2 are closed.

### WP1 — Template baseline audit (enables neoc 042, can start now)
An outside contributor builds from the public template, generates types, checks the ABI, runs the spec and follows the existing release workflow. Use a published example to exercise the manual consumer flow. Correct stale descriptions, mismatched pins and broken guide links found during the audit.
**Done when:** a clean checkout builds and passes the documented checks and a fresh consumer can install the existing release using public docs. Publishing and consuming a *new fixture by name* is WP9, because it needs the index and `neoc install`.

### WP2 — Package model, index and trust (enables neoc 040, neocloud 041 and 042; design 010, decision 042)
Keep the four artifacts separate. Decide the index format, its pinned source, and who may update it. Record the expected native archive digest per target in the committed index and copy it into the lock. Verify the actual bytes against that digest, then check the target and ABI. A tag resolves to a pinned revision, and an untagged package pins a full commit. Use the prototype scenarios to guide the acceptance checks.
**Done when:** G1 is closed.

### WP3 — `neoc install` (neoc 040)
- A clean project reaches `neoc run` with no hand-edited `.luaurc`, for `rc` and for Hyper v0.1.1 on each supported target.
- Lock pinned versions and transitive dependencies. A second clean install from the same inputs gives the same lock. Feed the installed dependency closure, exact package identities and digests into the existing sealer. Check that it rejects an incomplete or inconsistent tree.
- A fresh install fetches missing artifacts. `--locked` preserves the chosen versions and digests. `--offline` cuts off network access and names any missing artifact. Verify offline reinstall, build and run after caching or vendoring the complete locked inputs.
- Preserve hand-written aliases. If an alias points elsewhere, report the alias, file and `--alias` option. Record managed aliases in the lock and update only those on upgrade.
- Install reports the required grant for explicit operator or project-owner approval.
- Verify clear errors for a wrong or missing target, a bad checksum, an incompatible ABI, and a native install on Windows.

### WP4 — Guided `neoc init` and the package generator (neoc 041, design 011)
- Cover the new choices and documented `--kind` values. Record any changes to generated files in the requirements.
- Rust scaffolds a Cargo project. Experimental Zig is offered as WP5 allows.
- With no terminal, the current refusal text stays.
- A generated Rust package builds with the current `neoc-module` and mlua workflow, passes `neoc module check`, and installs by name through a test index pointing to its local fixture artifact.

### WP5 — Experimental Zig template (neoc 043, decision 043)
An actual project template the user wants, labelled experimental, with Rust as the supported path. Scope is one target, Linux x64, one pinned Zig version and one exact neoc release. The loader runs preflight on the exports and ABI string before opening a library ([`neoc-native`](../crates/neoc-native/src/lib.rs)). Check the pinned release’s actual Luau C exports, how the library reaches them, which symbols the existing loader requires, and whether a narrow, checked shim is needed. [Current host export configuration](../crates/neoc/build.rs)
- Build twice from the generated project with the pinned toolchain and compare hashes. Ship the type definition. Check the library ABI, call it with a grant and verify denial without one. If the template advertises sealed neocloud compatibility, verify admission and the same grant behaviour on the supported target.
- If the existing ABI is insufficient, write the concrete blocker and the decision in decision 043 *before* widening the ABI or advertising `--lang zig`. No other targets, Windows, or new ecosystem promise.

### WP6 — Publish a neocloud app (neocloud 044, integrates with WP8)
Use the ordinary release route in the [catalog README](../crates/neocloud/README.md#the-catalog-apps-from-release-archives), [decision 009](../crates/neocloud/requirements/decisions/009-install-from-release-archives.md) and [story 015](../crates/neocloud/requirements/stories/015-add-an-app-from-releases.md). The author archives the app directory with `neocloud.json` at its root, attaches it to a GitHub or GitLab release, and the asset pattern picks it. Write story 044 and its authoring steps from a clean `neocloud init` to a release another operator can add. Check the route with a release of the generated app, including a held release that asks for more modules ([decision 012](../crates/neocloud/requirements/decisions/012-hold-releases-that-ask-for-more.md)). Use the dependency-free app for this check. Catalogue support for a native-dependent sealed `.app.ntar` is a recorded compatibility gap, because [story 040](../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md) says release sync does not take one yet.
**Done when:** an author follows the written steps from a clean `neocloud init` to a release that story 015's flow accepts, and the compatibility gap is recorded. WP8 checks the named install end to end through the CLI and the API.

### WP7 — `neocloud run` (neocloud 043, independent of WP8)
Reuse `dev`. Discover the app through its manifest, including a custom entry and the generated template layout. Report an error if several projects could match.
- Prints local app and console URLs, streams logs and redeploys on a successful save.
- A broken edit keeps the last healthy revision serving, prints the error and recovers on the next good save.
- `.neocloud` data and revisions survive Ctrl-C and restart.
- Prints which grants dev mode made and reports denied grants.
- Verify `neocloud init`, `run`, edit and save independently before the install API is ready.

### WP8 — `neocloud install` and the API (neocloud 041 and 042, design 012, after WP3 and G2)
Use one command and one authenticated API for both neoc package kinds as app dependencies and for published apps. Reuse catalogue sources and sealed admission. App authors or a build worker seal dependencies before the serving node admits them.
- **Published app.** The node installs from the release source as story 015 does, including an app published through WP6. Use `--as` to choose the app name. Return a conflict on a duplicate name unless the caller explicitly chose an update. Required modules are held for approval unless `--grant` names them.
- **Dependency (`luau`, `native`) for an app.** The authoritative inputs are the app author's source (manifest, lock, files), because a deployed revision is immutable and content-addressed and a sealed archive cannot be edited without changing its digest. The flow is **plan** (resolved set, locked artifacts with target, digest and ABI, requested grants, the app's current revision and grants) then a **candidate** sealed by the author's client or a build worker, then **apply** through the existing admission. Apply names the plan's base revision and fails with a conflict if the live revision moved.
- **Apply outcome.** Keep the prior revision serving until admission succeeds. Apply only explicitly approved grant changes and grant native libraries by file name. A failed apply preserves the project, revision and grants. Verified cache bytes can be shared by digest, while each sealed archive carries its own copy and receives app-specific grants.
- **Open decision.** Decision 043 settles whether the caller plans and applies around its local seal, or a dedicated worker seals from registered source for a single API request. Both paths retain the same by-name outcome and plan and apply data. It also defines how an app name resolves to a release source and asset pattern, and how a name shared with a neoc package is disambiguated.
- Resolve and fetch during installation or build. Load native libraries from their app-local sealed archive.
- Integrate WP6 using a configured release lookup for its published fixture app. Install that app by name through the CLI and the API using fresh app names, then compare the outcomes.
- Verify Luau and native dependencies through sealed app admission here. WP9 also verifies the native package contributor workflow.

### WP9 — Contributor loop on a new fixture (neoc 042, with neocloud 041 for the consume side; needs WP3, and WP8 for the neocloud side)
Publish a new native fixture from the template to the index, then install it by name in a clean neoc project and in a neocloud app, with grant denied then granted. This is the first point where the template's release-to-consumer path is exercised by name.

### WP10 — In-tree module creation (neoc 044 and neocloud 045; separate workstream, after WP3 and WP8)
This work contributes to the platform itself. Scaffold `@neoc/*` and `@neocloud/*` modules in this repository with crate and runtime registration, generated types and a feature file. For neocloud, test granted access, denied access and isolation between apps. Use [the repo’s crate checks](../AGENTS.md#short-change--test-loops). Write the requirements in this milestone and agree with the owner on when to implement them.

## Cross-cutting acceptance

- **Compatibility.** Verify existing `lute pkg install` projects, hand aliases, `neoc.json` allow lists and documented `--kind` values.
- **Permissions.** Require an explicit grant by name to load a native library in neoc or neocloud.
- **Reproducibility.** Compare locks from two clean installs and compare `.app.ntar` bytes from two builds of the same inputs.
- **Rollback.** Interrupt `neoc install` after staging. Verify that the previous manifest, lock, hand-written `.luaurc`, active aliases and installed package files still work. A failed neocloud apply preserves the live revision and grants.
- **Docs.** Record settled findings in dated `_docs` journal entries and update the affected guides.

## Gates

| Gate | Question | Settled by |
| --- | --- | --- |
| G0 | Are the requirements consistent enough to code? | Passing link check, the story-level features, and resolved requirement conflicts. Scenarios follow per work package. |
| G1 | Do the index and lock capture the required identities and digests? | A fixture demonstrates the full dependency closure and digest match. Offline rebuild and a tamper refusal are runtime checks in WP3. |
| G2 | Is the neocloud target, adapter and build contract settled? | Decision 043, before WP8 code and before end-to-end signoff |
| G3 | What happens to Zig? | WP5 checks pass, or the blocker and decision are recorded |
| Ready | May the pull request leave draft? | Below |

**Ready for review** requires the following evidence.
- Every [feature](#features) delivered in this milestone has executable scenarios that pass, with no skipped or undefined steps. Any feature not delivered has an owner-agreed deferral or blocker recorded.
- WP3, WP4, WP6 and WP7 acceptance.
- Matching results from the WP8 CLI and API for `luau` and `native` dependencies and for published apps.
- The final clean demonstration after WP6, WP7 and WP8, with the separate sealed dependency checks in WP8 and WP9.
- A Rust fixture through the WP9 contributor loop, plus the checked experimental Zig template. A Zig blocker requires a documented decision with the owner before readiness.
- WP10 requirements and either implementation evidence or an agreed deferral.

## Handover

One branch, `plan/package-management-and-creation`, one draft pull request against `main`. The first slice is this file and the story-level features, with no implementation or publishing in it. Later commits name their work package. Update this file's status as evidence arrives and keep decisions as dated records. Delegation, build and review follow [AGENTS.md](../AGENTS.md#plan-build-review).
