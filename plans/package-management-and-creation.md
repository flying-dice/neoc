# Package management and creation

**Planning draft, 10 December 2026.** Requirements and acceptance checks come first. Implementation and test evidence will follow in the same draft pull request. Proposed requirements, feature paths and API shapes will be settled before implementation.

**Priority.** After Alpha and before the Beta UI work, stabilise how developers install, create and publish packages. The installer handles aliases. The milestone focuses on repeatable builds, compatibility and recovery.

## The outcome, in one view

| A person can… | By | Proof |
| --- | --- | --- |
| install a Luau or native package by name | `neoc install <package>` | WP3 |
| create a Luau or native package, with Rust and experimental Zig for native | `neoc init` for both kinds and `neocloud init` for native packages | WP4–WP6 |
| run a generated app locally with live redeploy | `neocloud run` | WP7 |
| install any of the three package kinds through neocloud | `neocloud install <package>` and one authenticated API | WP8 |
| publish a new package and consume it by name from a clean project | the public module template, the index | WP9 |
| create `@neoc/*` and `@neocloud/*` modules inside this repository | repo-native paths, kept apart from external packages | WP10 |

The final demonstration is a clean `neocloud init`, then `neocloud install`, `neocloud run`, an edit and save, and a `neocloud deploy`. It runs only after WP7 and WP8 are both done.

## Terms

| Term | Meaning |
| --- | --- |
| package | An installable unit chosen by name. Kinds: `luau`, `native`, and for neocloud also `app`. The user never has to know the kind. |
| app | A runnable project created by `neocloud init <app>` and distributed through the app catalogue. |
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
| `neoc init [dir]` | Choose an app, Luau package or native package. The native option prompts for Rust or experimental Zig. `--kind` values keep working. | The flow is decided. Validate flags in WP4. |
| `neocloud init <app>` | Generate the runnable app template by default. | Decided |
| `neocloud init <dir> --kind native-package [--lang rust\|zig]` | The same native generator from this CLI. | The shared generator is decided. Validate flags in WP6. |
| `neocloud run` | Start the local node from the app project, deploy it, print URLs and logs, and redeploy on save. | Decided (WP7) |
| `neocloud install <package> [--app <name>] [--as <name>] [--grant <module>]` | All three kinds, same command, by name. | The command is decided. Settle its contract in WP8. |
| `POST /api/installs` (plan and apply) | Proposed authenticated API shared by the CLI and direct API clients. | Validate (WP8) |

## Requirements to update before code

Numbers are proposals. Pages follow the house planning and build rules in [AGENTS.md](../AGENTS.md#plan-build-review).

| File | Change |
| --- | --- |
| `crates/neoc/requirements/index.md`, [story 012](../crates/neoc/requirements/stories/012-start-a-project.md), [design 003](../crates/neoc/requirements/designs/003-neoc-init.md) | Index the new pages and update the init and install flows. |
| neoc stories 040 (install by name), 041 (create a package), 042 (contribute a native module from the template) | Acceptance as in the work packages. |
| neoc designs 010 (package model, index, lock) and 011 (native package generator), [design 009](../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md) and [story 035](../crates/neoc/requirements/stories/035-publish-a-native-package.md) | Create the two designs and revise the existing pages to cover named installs and sealed builds. |
| neoc decisions 042 (index and source trust), 043 (Zig experimental scope) | Record choices and gates. |
| `crates/neocloud/requirements/index.md`, [design 002](../crates/neocloud/requirements/designs/002-control-api-and-mcp.md), stories 041 (attach a package to an app), 042 (install a catalogue app by name), 043 (run an app locally), [story 008](../crates/neocloud/requirements/stories/008-develop-with-a-local-node-that-redeploys-on-save.md) and [009](../crates/neocloud/requirements/stories/009-start-an-app-from-a-template.md) | New and amended pages. |
| neocloud design 012 (install API) and decision 043 (install contract) | Record the target, adapter and build contract for G2. |
| `crates/neoc/features/040-…`, `041-…`, `042-….feature`, `spec/neoc/`, `crates/neocloud/features/` and `spec/neocloud/` | Black-box checks written before code. |
| `_docs/packages/`, `_docs/native-modules/`, `_docs/README.md` | Revise guides and add dated `log/` entries for the Zig result and the trust model. |
| In-tree module stories and a design (WP10) | Requirements for `@neoc/*` and `@neocloud/*` creation. |

## Work packages, in dependency order

### WP0 — Requirements and contracts (docs only)
Write the requirements and initial checks listed above. Settle the neocloud contract (G2), including where an app is sealed when dependencies change.
**Done when:** the vault link check passes, the first feature files exist and fail for the right reason, and G0 and G2 are closed.

### WP1 — Template baseline audit (can start now)
An outside contributor builds from the public template, generates types, checks the ABI, runs the spec and follows the existing release workflow. Use a published example to exercise the manual consumer flow. Correct stale descriptions, mismatched pins and broken guide links found during the audit.
**Done when:** a clean checkout builds and passes the documented checks and a fresh consumer can install the existing release using public docs. Publishing and consuming a *new fixture by name* is WP9, because it needs the index and `neoc install`.

### WP2 — Package model, index and trust (design 010, decision 042)
Keep the four artifacts separate. Decide the index format, its pinned source, and who may update it. Record the expected native archive digest per target in the committed index and copy it into the lock. Verify the actual bytes against that digest, then check the target and ABI. A tag resolves to a pinned revision, and an untagged package pins a full commit. Use the prototype scenarios to guide the acceptance checks.
**Done when:** G1 is closed.

### WP3 — `neoc install` (story 040)
- A clean project reaches `neoc run` with no hand-edited `.luaurc`, for `rc` and for Hyper v0.1.1 on each supported target.
- Lock pinned versions and transitive dependencies. A second clean install from the same inputs gives the same lock. Feed the installed dependency closure, exact package identities and digests into the existing sealer. Check that it rejects an incomplete or inconsistent tree.
- A fresh install fetches missing artifacts. `--locked` preserves the chosen versions and digests. `--offline` cuts off network access and names any missing artifact. Verify offline reinstall, build and run after caching or vendoring the complete locked inputs.
- Preserve hand-written aliases. If an alias points elsewhere, report the alias, file and `--alias` option. Record managed aliases in the lock and update only those on upgrade.
- Install reports the required grant for explicit operator or project-owner approval.
- Verify clear errors for a wrong or missing target, a bad checksum, an incompatible ABI, and a native install on Windows.

### WP4 — Guided `neoc init` and the shared generator (stories 041 and 042, design 011)
- Cover the new choices and documented `--kind` values. Record any changes to generated files in the requirements.
- With no terminal, the current refusal text stays.
- A generated Rust package builds with the current `neoc-module` and mlua workflow, passes `neoc module check`, and installs by name through a test index pointing to its local fixture artifact.

### WP5 — Experimental Zig template (decision 043)
An actual project template the user wants, labelled experimental, with Rust as the supported path. Scope is one target, Linux x64, one pinned Zig version and one exact neoc release. The loader runs preflight on the exports and ABI string before opening a library ([`neoc-native`](../crates/neoc-native/src/lib.rs)). Check the pinned release’s actual Luau C exports, how the library reaches them, which symbols the existing loader requires, and whether a narrow, checked shim is needed. [Current host export configuration](../crates/neoc/build.rs)
- Build twice from the generated project with the pinned toolchain and compare hashes. Ship the type definition. Check the library ABI, call it with a grant and verify denial without one. If the template advertises sealed neocloud compatibility, verify admission and the same grant behaviour on the supported target.
- If the existing ABI is insufficient, write the concrete blocker and the decision in decision 043 *before* widening the ABI or advertising `--lang zig`. No other targets, Windows, or new ecosystem promise.

### WP6 — Native flow from `neocloud init`
`neocloud init <app>` still writes the runnable app. Choosing a native package opens the language prompt and provides the package publishing instructions.
**Done when:** the shared generator produces the same native project from both CLIs for Rust (and Zig once WP5 allows) and the app default is unchanged in behavior.

### WP7 — `neocloud run` (story 043, independent of WP8)
Reuse `dev`. Discover the app through its manifest, including a custom entry and the generated template layout. Report an error if several projects could match.
- Prints local app and console URLs, streams logs and redeploys on a successful save.
- A broken edit keeps the last healthy revision serving, prints the error and recovers on the next good save.
- `.neocloud` data and revisions survive Ctrl-C and restart.
- Prints which grants dev mode made and reports denied grants.
- Verify `neocloud init`, `run`, edit and save independently before the install API is ready.

### WP8 — `neocloud install` and the API (stories 041 and 042, design 012, after WP3 and G2)
Use one command and one authenticated API for all three kinds. Reuse catalogue sources and sealed admission. App authors or a build worker seal dependencies before the serving node admits them.
- **Catalogue app (`app`).** The node installs from the release source as story 015 does. Use `--as` to choose the app name. Return a conflict on a duplicate name unless the caller explicitly chose an update. Required modules are held for approval unless `--grant` names them.
- **Dependency (`luau`, `native`) for an app.** The authoritative inputs are the app author's source (manifest, lock, files), because a deployed revision is immutable and content-addressed and a sealed archive cannot be edited without changing its digest. The flow is **plan** (resolved set, locked artifacts with target, digest and ABI, requested grants, the app's current revision and grants) then a **candidate** sealed by the author's client or a build worker, then **apply** through the existing admission. Apply names the plan's base revision and fails with a conflict if the live revision moved.
- **Apply outcome.** Keep the prior revision serving until admission succeeds. Apply only explicitly approved grant changes and grant native libraries by file name. A failed apply preserves the project, revision and grants. Verified cache bytes can be shared by digest, while each sealed archive carries its own copy and receives app-specific grants.
- **Open decision.** Decision 043 settles whether the caller plans and applies around its local seal, or a dedicated worker seals from registered source for a single API request. Both paths retain the same by-name outcome and plan and apply data.
- Resolve and fetch during installation or build. Load native libraries from their app-local sealed archive.

### WP9 — Contributor loop on a new fixture (needs WP3, and WP8 for the neocloud side)
Publish a new native fixture from the template to the index, then install it by name in a clean neoc project and in a neocloud app, with grant denied then granted. This is the first point where the template's release-to-consumer path is exercised by name.

### WP10 — In-tree module creation (separate workstream, after WP3 and WP8)
Scaffold `@neoc/*` and `@neocloud/*` modules in this repository with crate and runtime registration, generated types and a feature file. For neocloud, test granted access, denied access and isolation between apps. Use [the repo’s crate checks](../AGENTS.md#short-change--test-loops). Write the requirements in this milestone and agree with the owner on when to implement them.

## Cross-cutting acceptance

- **Compatibility.** Verify existing `lute pkg install` projects, hand aliases, `neoc.json` allow lists and documented `--kind` values.
- **Permissions.** Require an explicit grant by name to load a native library in neoc or neocloud.
- **Reproducibility.** Compare locks from two clean installs and compare `.app.ntar` bytes from two builds of the same inputs.
- **Rollback.** Interrupt `neoc install` after staging. Verify that the previous manifest, lock, hand-written `.luaurc`, active aliases and installed package files still work. A failed neocloud apply preserves the live revision and grants.
- **Docs.** Record settled findings in dated `_docs` journal entries and update the affected guides.

## Gates

| Gate | Question | Settled by |
| --- | --- | --- |
| G0 | Are the requirements consistent enough to code? | Passing link check, written feature files and resolved requirement conflicts |
| G1 | Do the index and lock capture the required identities and digests? | A fixture demonstrates the full dependency closure and digest match. Offline rebuild and a tamper refusal are runtime checks in WP3. |
| G2 | Is the neocloud target, adapter and build contract settled? | Decision 043, before WP8 code and before end-to-end signoff |
| G3 | What happens to Zig? | WP5 checks pass, or the blocker and decision are recorded |
| Ready | May the pull request leave draft? | Below |

**Ready for review** requires the following evidence.
- WP3, WP4, WP6 and WP7 acceptance.
- Matching results from the WP8 CLI and API for `luau`, `native` and `app`.
- The final clean demonstration after WP7 and WP8.
- A Rust fixture through the WP9 contributor loop, plus the checked experimental Zig template. A Zig blocker requires a documented decision with the owner before readiness.
- WP10 requirements and either implementation evidence or an agreed deferral.

## Handover

One branch, `plan/package-management-and-creation`, one draft pull request against `main`. This file is the first commit, with no implementation or publishing in it. Later commits name their work package. Update this file's status as evidence arrives and keep decisions as dated records. Delegation, build and review follow [AGENTS.md](../AGENTS.md#plan-build-review).
