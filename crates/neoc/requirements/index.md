---
type: requirements-index
status: "DRAFT"
---

# neoc product requirements

neoc is a Luau runtime and its `neoc` command line. It runs scripts, apps and libraries with a curated standard library, loads only the modules a run was allowed, and lets teams add their own Rust modules.

**Direction since 6 December 2026:** neoc becomes a drop-in replacement for [Lute](https://github.com/luau-lang/lute), the way Bun is for Node. Lute's APIs behave the same on neoc (`require`, `@lute/*`, and Lute's own Luau library `@std/*` and `@batteries/*`), and neoc's own reference-first library, toolchain and zero-trust model sit on top under `@neoc/` ([decision 025](decisions/025-be-a-drop-in-replacement-for-lute.md)). [Story 030](stories/030-run-my-lute-project-unchanged.md) carries the work one slice at a time; pages written for the Lua 5.1 conventions are marked superseded or changing.

## Objective

Bring the supply chain inside the runtime: a rich library of modules backed by popular Rust crates, so the Luau environment is just business logic. Core engineers build abstract platform modules; product engineers iterate quickly on top of them; home-lab users get "all the usual home-labbing goodness without a million dependencies in every little random idea". A run can use only what it was allowed, as under Deno, and what ships (a bundle, a package, an executable) carries what it needs and nothing it was not given.

## Users

- **Product engineers** write Luau apps and libraries and run them, locally and in CI.
- **Core and platform engineers** build native modules and embed the runtime in a platform such as NeoCloud.
- **Home-lab users** run small tools and want one file or one command, with no dependency tree.
- **CI** runs scripts with no terminal, and needs clear, deterministic failures.

## Stories

- [Run a script with only the modules it was allowed](stories/001-run-with-only-allowed-modules.md)
- [Decide at a permission prompt](stories/002-decide-at-a-permission-prompt.md)
- [Grant modules with flags](stories/003-grant-modules-with-flags.md)
- [Be refused clearly when there is nobody to ask](stories/004-refuse-clearly-without-a-terminal.md)
- [Remember allowed modules in neoc.json](stories/005-remember-allowed-modules-in-config.md)
- [Remember answers for an archive I cannot modify](stories/006-remember-answers-for-archives.md)
- [Run an app from a folder, a zip or a tar.gz](stories/007-run-an-app-from-a-folder-or-archive.md)
- [Require my own Luau files](stories/008-require-my-own-luau-files.md)
- [Control where modules are found, the Lua way](stories/009-control-where-modules-are-found.md)
- [Use a native module](stories/010-use-a-native-module.md)
- [Refuse a native module built for another neoc](stories/011-refuse-a-native-module-built-for-another-neoc.md)
- [Start a project of the right kind](stories/012-start-a-project.md)
- [Build my native module with cargo and no surprises](stories/013-build-a-native-module-with-cargo.md)
- [Ship an app as one bundle file](stories/014-ship-an-app-as-one-bundle-file.md)
- [Compile an app to one executable](stories/015-compile-an-app-to-one-executable.md)
- [Run a compiled executable under zero trust](stories/016-run-a-compiled-executable-safely.md)
- [Understand a failure from its message](stories/017-understand-a-failure.md)
- [Use the built-in modules for common needs](stories/018-use-built-in-modules.md)
- [Embed the runtime with my own policy and source](stories/019-embed-the-runtime.md)
- [Run an inline snippet](stories/020-run-an-inline-snippet.md)
- [Pass arguments to a script](stories/021-pass-arguments-to-a-script.md)
- [Run a script by naming it](stories/022-run-many-scripts-and-globs.md) (several scripts and globs retired by [decision 037](decisions/037-arguments-after-the-script-are-the-scripts.md))
- [Run test files and read the verdict](stories/023-run-tests.md)
- [Rely on the exit status and a clean shutdown](stories/024-rely-on-exit-status.md)
- [Workers never get more than the script that started them](stories/025-workers-inherit-permissions.md)
- [Run scripts as plain Luau text](stories/026-run-scripts-as-plain-luau-text.md)
- [Know where neoc keeps what is mine](stories/027-know-where-neoc-keeps-its-files.md)
- [Test my native module with a released neoc](stories/028-test-a-native-module-with-a-released-neoc.md)
- [Develop, bench and release my native module at one NeoC version](stories/029-develop-a-native-module-at-one-neoc-version.md)
- [Every runtime API is typed in my editor](stories/032-every-runtime-api-is-typed.md)

### Lute compatibility

- [Run my Lute project on neoc unchanged](stories/030-run-my-lute-project-unchanged.md) (the goal: 25 of Lute's 26 test files pass, `std/luau` all but `typeofModule`; the plan and scoreboard)
- [Use Lute's JSON library unchanged](stories/031-use-lutes-json-library-unchanged.md) (slice 1)
- [Run Lute's standard-library and batteries tests on both runtimes](stories/037-run-lutes-std-and-batteries-tests-on-both-runtimes.md) (the full `tests/std` and `tests/batteries` suites on Lute and neoc, with the three `typeofModule` exceptions on neoc)

### Packages and apps for each target

- [Ship an app for each target](stories/033-ship-an-app-for-each-target.md)
- [Run an app archive](stories/034-run-an-app-archive.md)
- [Publish a native package](stories/035-publish-a-native-package.md)
- [Install a published Luau package](stories/038-install-a-published-luau-package.md) (a published package with a transitive dependency, installed by the pinned Lute and run unchanged on Lute and neoc)

- [Install a package by name](stories/040-install-a-package-by-name.md)
- [Author a package](stories/041-author-a-package.md)

### Built-in modules

- [Contribute a built-in module](stories/044-contribute-a-built-in-module.md)
- [Built-in module contribution template](../contributor-template/README.md)
- [Read and write YAML](stories/039-read-and-write-yaml.md) (`@neoc/yaml`, a battery and not a native module; the NeoCloud catalog offers it too)



### Installing

- [Run the released binary on a stock machine](stories/036-run-the-released-binary-on-a-stock-machine.md)

## Designs

- [Permission prompt and refusal](designs/001-permission-prompt-and-refusal.md)
- [neoc.json and the per-user trust store](designs/002-neoc-json-and-trust-store.md)
- [neoc init flow](designs/003-neoc-init.md)
- [Native module contract](designs/004-native-module-contract.md)
- [Packages, bundles and compiled executables](designs/005-package-bundle-and-compile.md)
- [Built-in module catalogue and the script environment](designs/006-built-in-module-catalogue.md)
- [Native modules live in their own repositories](designs/007-vendored-native-plugins.md)
- [Module authoring process after the Lute pivot](designs/008-module-authoring-process.md) (analysis of 2026-12-06: the process, gaps in neoc-module-dev-skill and mlua-ir, order of work)
- [App archives and native packages](designs/009-app-archives-and-native-packages.md) (the `.app.ntar`, the native package manifest, the checks and their messages)
- [Native modules that wait](designs/010-native-modules-that-wait.md) (`neoc_module::wait`, the registry function and the waker behind it)

## Decisions

- [Bring the supply chain inside the runtime](decisions/001-bring-the-supply-chain-inside-the-runtime.md)
- [Deny modules by default, per module](decisions/002-deny-modules-by-default.md)
- [Ask at the first require, showing the call site](decisions/003-ask-per-module-at-first-require.md)
- [Write allow always where the code lives](decisions/004-write-allow-always-where-the-code-lives.md)
- [Local Luau files need no permission; native libraries do](decisions/005-trust-local-luau-files-but-not-native-libraries.md)
- [Follow Lua 5.1 module loading exactly](decisions/006-follow-lua-51-module-loading-exactly.md) (superseded by [decision 027](decisions/027-resolve-modules-by-luau-require-by-string.md))
- [Let people bring native modules, checked for version](decisions/007-let-people-bring-native-modules.md)
- [Cargo builds native releases on the author’s runners](decisions/008-never-run-cargo.md)
- [Support dynamic native modules on Linux and macOS only](decisions/009-support-native-modules-on-linux-and-macos-only.md)
- [Compiled executables carry their grants and never prompt](decisions/010-compiled-executables-carry-their-grants-and-never-prompt.md)
- [Share one implementation of loading and packaging with NeoCloud](decisions/011-share-one-loading-and-packaging-implementation.md)
- [Ship as one bundle file, as a package, or as an executable](decisions/012-ship-as-a-bundle-or-a-package.md)
- [Offer four project kinds](decisions/013-offer-four-project-kinds.md)

- [Read a package into memory, under limits](decisions/014-read-packages-into-memory-under-limits.md)
- [Never run Luau bytecode](decisions/015-never-run-luau-bytecode.md)
- [A worker is never offered more than its parent](decisions/016-workers-never-get-more-than-their-parent.md)
- [Retire the neoc language: neoc runs Luau only](decisions/017-retire-the-neoc-language.md)
- [An executable is a copy of neoc with the app appended](decisions/018-an-executable-is-a-copy-of-neoc.md)
- [A package's own allow list is a request the person confirms](decisions/019-a-packages-allow-list-is-a-request.md) (decided by the user, 2026-12-02; built)
- [Allow-all executables are a deliberate escape hatch](decisions/020-allow-all-executables-are-a-deliberate-escape-hatch.md) (decided by the user)
- [Native allow always records the module name only](decisions/021-native-grants-record-the-name-only.md) (decided by the user)
- [No backward-compatibility or migration obligations before the first release](decisions/022-no-compatibility-obligations-before-the-first-release.md) (decided by the user)
- [neoc works offline and needs no toolchain; building Rust is the user's job](decisions/023-neoc-works-offline-and-needs-no-toolchain.md) (decided by the user)
- [Grade performance against the pinned OpenResty reference, where a criterion asks](decisions/024-grade-performance-against-the-openresty-reference.md) (decided by the product owner; superseded for neoc by [decision 026](decisions/026-lute-is-neocs-reference.md), still NeoCloud's)
- [Be a drop-in replacement for Lute](decisions/025-be-a-drop-in-replacement-for-lute.md) (decided by the product owner, 2026-12-06)
- [Lute is neoc's reference for compatibility and performance](decisions/026-lute-is-neocs-reference.md) (decided by the product owner, 2026-12-06)
- [Resolve modules by Luau's require-by-string rules, as Lute does](decisions/027-resolve-modules-by-luau-require-by-string.md) (decided by the product owner, 2026-12-06)
- [Run Lute's own Luau library unchanged](decisions/028-run-lutes-own-luau-library-unchanged.md) (decided by the product owner, 2026-12-06)
- [neoc's own library lives under `@neoc/` and stays reference-first](decisions/029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md) (decided by the product owner, 2026-12-06)
- [Environment variables configure the allow list, alongside the flags](decisions/030-environment-variables-configure-the-allow-list.md) (decided by the product owner, 2026-12-06)
- [A grant trusts everything the module can do, `@lute/process` included](decisions/031-a-grant-trusts-everything-the-module-can-do.md) (decided by the product owner, 2026-12-06)
- [No Luau type checker for now: `luau.typeofModule` stays absent](decisions/032-no-luau-type-checker-for-now.md) (decided by the product owner, 2026-12-06)
- [Native modules are required through Luau aliases](decisions/033-native-modules-are-required-through-luau-aliases.md) (decided by the product owner, 2026-12-06)
- [neoc's own and third-party modules keep fd-build's error model](decisions/034-neoc-modules-keep-fd-builds-error-model.md) (decided by the product owner, 2026-12-06)
- [Type definitions are one `.luau` file per module](decisions/035-type-definitions-are-one-luau-file-per-module.md) (decided by the product owner, 2026-12-06)
- [External modules move to the new process after `lute` lands, as v0.3.0](decisions/036-external-modules-move-after-lute-lands-as-v0-3-0.md) (decided by the product owner, 2026-12-06)
- [Every argument after the script is the script's, and NeoCloud keeps full frames](decisions/037-arguments-after-the-script-are-the-scripts.md) (decided by the coordinator, approved by the overnight supervisor, 2026-12-07)
- [`collectgarbage` is offered beyond Lute, with Luau's own options](decisions/038-collectgarbage-is-offered-beyond-lute.md) (decided by the user, 2026-12-07)
- [Intel Macs are not supported](decisions/039-intel-macs-are-not-supported.md) (decided by the user, 2026-12-08)
- [Type definitions ship as a package a project installs](decisions/040-type-definitions-ship-as-a-package-a-project-installs.md) (decided by the product owner, 2026-12-08, Jira NEOC-749)
- [An app ships as one `.app.ntar` per target, carrying its native dependencies](decisions/041-an-app-ships-as-one-ntar-per-target.md) (decided by the product owner, 2026-12-08; amends 012, 014, 023 and 033)
- [CI runs in one pinned image, from one script, the same way locally](decisions/042-ci-runs-in-one-pinned-image-from-one-script.md) (decided by the user, 2026-12-12)
- [A native module waits through the host's own async functions](decisions/043-native-modules-wait-through-the-host.md) (proposed)
- [There is one way to wait, whoever resumes the coroutine](decisions/044-one-way-to-wait.md) (proposed)
- [A Luau module goes to another VM as it is, not required again](decisions/045-a-module-goes-along-as-it-is.md) (proposed)
- [Functions that are hot get native code, made once for the process](decisions/046-hot-functions-get-native-code.md) (proposed)

## Scope

- A permission model for modules: prompt, flags, `neoc.json`, trust store, refusal.
- Lute compatibility: Luau require-by-string, the native `@lute/*` modules, Lute's own `@std/*` and `@batteries/*` running unchanged, and `task` ordering on tokio.
- neoc's own reference-first library under `@neoc/`, with exact conversion to and from Lute's values.
- Native modules written in Rust with mlua, their version check, and `neoc init` for four project kinds.
- Running: a script, an inline snippet, many scripts and globs, test files, arguments, exit status.
- Packaging: folder, `.zip`, `.tar.gz`, `neoc bundle`, `neoc compile`.
- The loading and packaging core that NeoCloud shares (NeoCloud's own behaviour is in the [NeoCloud requirements](../../neocloud/requirements/index.md)).

## Non-functional requirements

- **Zero trust by default.** A run can use only the modules allowed by a flag, `neoc.json`, the trust store or an answer at the prompt. Nothing a script does widens its own permissions. Pure Luau needs no permission. Verifiable: a script requiring `@neoc/fs` with no allow fails with a denial naming the call site.
- **Lute semantics.** What Lute's APIs promise, neoc does: Lute's own tests at the pinned release pass on neoc except the files listed as deferred ([decision 026](decisions/026-lute-is-neocs-reference.md)). Deliberate departures are listed in the open questions, not scattered. (This replaces "Standard Lua semantics", [decision 006](decisions/006-follow-lua-51-module-loading-exactly.md).)
- **Performance against Lute.** Paired workloads take at most 1.5x Lute's time and warn above 1.1x; OpenResty remains the reference for NeoCloud only.
- **Actionable error messages.** A failure about modules, permissions or packaging names what happened, shows the call site where there is one, and says what to do ([Understand a failure from its message](stories/017-understand-a-failure.md)).
- **Offline execution.** Running, bundling, sealing installed inputs, compiling from prebuilt libraries and scaffolding work offline. Explicit package installation fetches source or checked target archives. Native development uses the author's Rust toolchain. [Decision 023](decisions/023-neoc-works-offline-and-needs-no-toolchain.md)
- **No terminal, no hang.** With no terminal, or `--no-prompt`, neoc never waits for input. A compiled executable never prompts.
- **Platform support.** Linux and macOS support everything. On Windows, dynamic native modules are not supported (a known limit); the rest of the platform story on Windows is open (question 15).
- **Determinism of shipped artefacts.** A compiled executable behaves the same wherever it is copied; what it may load is fixed when it is built.
- **Safety of native code.** A native library runs with the process's full power and is allowed by name; a library built for another neoc is refused before its `luaopen_` code runs (its load-time initialisers do run first: question 16).

## Assumptions

- Before the first release there is no backward-compatibility or migration obligation ([decision](decisions/022-no-compatibility-obligations-before-the-first-release.md)).
- Users are people who write or run Luau and are comfortable at a command line.
- Native-module authors already know Rust and mlua; many come from DCS World hooks.
- The first version of this vault came from the READMEs and the user's decisions. It has since been checked against the code and its tests; each story ends with a "Status today" line, and a README that disagreed with the code is noted in the open questions. The user allowed reading the code for this initial build-out.

## Out of Scope

- Running cargo, installing Rust, or managing crates: neoc is not a Rust toolchain.
- An operating system sandbox: allowing a module trusts the script with all that module can do.
- Per-capability permissions inside a module (for example, only some paths of `@neoc/fs`).
- Dynamic native modules on Windows.
- NeoCloud's own behaviour (hosting, grants by an operator, clusters).
- Compatibility with anything before the first release.
- A UI: neoc has no screen, so there is no prototype stage.
- Lute's own command line and toolchain (`lute test`, `lint`, `format`, `doc`, `pkg`, `debug`, `self`): neoc brings its own ([decision 025](decisions/025-be-a-drop-in-replacement-for-lute.md)).
- Lute's implementation underneath its API (libuv, its scheduler's internals): neoc stays on tokio.

## Issues to revisit

neoc's own known gaps, left open on purpose, with the evidence to pick them up: [revisit.md](revisit.md).

## Open questions

Each item quotes the statements in tension, with their source: a user decision of 2026-12-02 ("decision"), a README, or the code as read. Eight earlier contradictions were settled by the user on 2026-12-02 and are now decisions: a package's own `allow` is a request ([decision](decisions/019-a-packages-allow-list-is-a-request.md)), allow-all executables are an escape hatch ([decision](decisions/020-allow-all-executables-are-a-deliberate-escape-hatch.md)), native grants are by name ([decision](decisions/021-native-grants-record-the-name-only.md)), no compatibility before release ([decision](decisions/022-no-compatibility-obligations-before-the-first-release.md)) and offline with no toolchain ([decision](decisions/023-neoc-works-offline-and-needs-no-toolchain.md)). The three that belong to NeoCloud are in its vault. Nothing below awaits the user as a contradiction of a decision; these are what reading the code left.

### Zero trust against what ships and runs

1. **Allow once in the run that builds.** README: "never an 'allow once' answer". Code: a `@neoc/compile` build under an allow once answer finishes silently and the executable lacks the module, refused at first use. Should the build warn, refuse, or offer allow always? See [Compile an app to one executable](stories/015-compile-an-app-to-one-executable.md).
2. **Two ways to compile, two rules.** README: `@neoc/compile` "carries the modules the building script had been granted" and "embeds only its script", `neoc compile` "embeds them" and uses "the modules `neoc.json` allows". Code: `neoc compile` has no `--allow`, no prompt and no `-A`; it carries `neoc.json` only. Both exist; should they keep different rules? See [Packages, bundles and compiled executables](designs/005-package-bundle-and-compile.md). Decision in Jira: [NEOC-563](https://flying-dice.atlassian.net/browse/NEOC-563).
3. **Upward lookup can grant.** README: "neoc looks for `neoc.json` in the current directory and then in each directory above it". Code confirms it starts at the working directory (not the script's) and the same lookup feeds `bundle` and `compile`, so a `neoc.json` planted in a parent folder grants modules to every script run beneath it and to an executable built there. A package run ignores it. Should a parent file count? See [neoc.json and the per-user trust store](designs/002-neoc-json-and-trust-store.md).
4. **Directory content is not keyed.** An archive's acceptance of the package's request is keyed by its content (a changed archive asks again); a directory's is keyed by its path, so editing the directory's `neoc.json` to ask for more modules asks again only for the new ones, and editing its code does not ask. A module allowed always at a per-module prompt in a directory is written to that directory's own `neoc.json`, which is the request, and is recorded as accepted in the trust store too, so the next run does not ask again (settled). Open: intended that a directory is keyed by its path, or should it key on its content too?
5. **Local Luau files need no permission.** Decision: "Local Luau files load without a prompt". Code: scripts and compiled executables read the disk, so assigning `package.path` (even to an absolute template) lets `require` read any `.luau` or `.lua` file the user can read; a package run is confined to the package. Is a file outside the project root an exception for scripts and executables? See [Trust local Luau files, but not native libraries](decisions/005-trust-local-luau-files-but-not-native-libraries.md).
6. **Settled: bare names in `allow` are not checked.** The README now says only namespaced names (`@neoc/jsn`) are checked and a bare (native) name is a library's name, checked when the library is required through an alias or a path (decision 033).
7. **An executable inherits the build script's own grants.** README: carries "the modules the building script had been granted". Code: a `@neoc/compile` build carries `@neoc/compile` itself and everything else the building script needed (for example `@neoc/fs`), so a built app can build executables. Should the carried set be only what the app needs? See [Run a compiled executable under zero trust](stories/016-run-a-compiled-executable-safely.md).
8. **Settled: a refusal quotes the file the `require` is in.** The framed snippet is cut from that file (the entry script, another Luau file of the script, package or bundle), as the story says. See [Be refused clearly when there is nobody to ask](stories/004-refuse-clearly-without-a-terminal.md).

### Module loading against Lua 5.1 §5.3

Superseded by [decision 027](decisions/027-resolve-modules-by-luau-require-by-string.md): questions 9 to 11 describe the Lua 5.1 loader that Luau's require-by-string replaces, and are kept as a record.

9. **Settled: what `neoc.json` holds.** `allow`, and in a package `main` (or `entry`); every other key is kept in place when allow always rewrites the file. The READMEs now say so. See [neoc.json and the per-user trust store](designs/002-neoc-json-and-trust-store.md).
10. **Departures from §5.3 that are deliberate.** The default `package.path` is `./?.luau;./?.lua;./?/init.luau;./?/init.lua` (there is no `package.cpath` since NEOC-728); `./?/init.*` is not among Lua 5.1's `./`-relative defaults. README says "the extensions are the only change from Lua's default", which is not true of `init.*`. Also a name with `/`, `\`, `:` or NUL is never a file (stricter than §5.3, and it answers whether `:` is allowed in file names: it is not). Accept each as deliberate and record it, or revert?
11. **Settled: bundles and runtime path changes.** A `package.path` assigned at run time is not followed, and the bundle step now warns about each assignment (file and line), as it does for a computed `require`. See [Ship an app as one bundle file](stories/014-ship-an-app-as-one-bundle-file.md).

### One implementation with NeoCloud

12. **Shared loading, different trust.** Decision: "one implementation shared with NeoCloud" ([Share one loading and packaging implementation](decisions/011-share-one-loading-and-packaging-implementation.md)). Examples README: in neoc `neoc.json` allows modules, in NeoCloud "the app declares and is granted it" (`apis`), and a NeoCloud app "cannot carry native files". Code: `neoc run` reads only `neoc.json` for grants and ignores a package's `neocloud.json`; the bundle header carries both. Are `allow` and `apis` two names for one concept? Is a native file in a package allowed there?
13. **Native names in NeoCloud.** Settled by NEOC-728 (owner's decision, 8 December 2026): NeoCloud no longer finds native modules through the operator's `LUA_CPATH`, and loads none until an app carries its own in its `.app.ntar` (NEOC-768; NeoCloud's decision 040 supersedes its decision 014). The open-and-compare check stays one function, which the `.app.ntar` admission will use.

### Native modules

14. **Version check: identical or compatible?** Decision: "neoc checks a module's version compatibility". Code and README: an exact string match. The string holds the interface number, Luau release and mlua version, not neoc's own version, so a neoc release alone does not break libraries (README implies it does). Keep exact, or add a range? See [Refuse a native module built for another neoc](stories/011-refuse-a-native-module-built-for-another-neoc.md).
15. **Windows: "Not on Windows yet".** README: "Not on Windows yet." and "`lib?.dll` is reserved". Decision: Windows is "a known limit". Code: neoc builds for Windows (`.dll` recognised as a native file, a Windows shutdown path), yet the cache and trust folders need `HOME`, which Windows usually lacks. Does neoc itself support Windows, and what does `neoc compile` do there? See [Support native modules on Linux and macOS only](decisions/009-support-native-modules-on-linux-and-macos-only.md).
16. **Settled: "refused before any of its code runs".** The check reads the library file (its `neoc_module_abi` export and the ABI string it carries) before opening it, so a refused library is never opened and its load-time initialisers never run. See [Refuse a native module built for another neoc](stories/011-refuse-a-native-module-built-for-another-neoc.md).
17. **Settled: `loadlib` names the permission as `require` does.** The file's name up to its first dot without a leading `lib`: `libmy_lib.dylib` is `my_lib`, so `--allow my_lib` covers both.

### Gaps

18. **Settled: a home folder is needed only where something is kept.** The cache folder is looked up only when a library is to be extracted, so a compiled executable or a folder package with none runs without `HOME`; an archive run still needs the trust store ([Know where neoc keeps what is mine](stories/027-know-where-neoc-keeps-its-files.md)).
19. **Limits count a folder's every entry.** Settled: every file of a folder counts toward the 32 MiB, whether or not neoc reads it. Open: `neoc run <dir>` counts every non-hidden file and folder against the 2,000-entry limit too, including a Rust `target/` folder, so an `app-rust` project folder is probably refused. Should a folder be read differently from an archive (skip `target/`)? See [Run an app from a folder, a zip or a tar.gz](stories/007-run-an-app-from-a-folder-or-archive.md). Decision in Jira: [NEOC-562](https://flying-dice.atlassian.net/browse/NEOC-562).
20. **`*.test.luau` is not a test file.** README says nothing; the code summarises only `*.test.lua` and `*.spec.lua`, so a `greet.test.luau` runs, prints no summary and a failing test does not fail the run. Intended, given that the apps use `.luau`? See [Run test files and read the verdict](stories/023-run-tests.md). Decision in Jira: [NEOC-561](https://flying-dice.atlassian.net/browse/NEOC-561).
21. **Ctrl-C on a script that ignores shutdown.** Settled on 2026-12-06, with Lute as the reference (Lute exits on Ctrl-C): the first Ctrl-C or SIGTERM fires the shutdown signal of `@neoc/workers`; a script waiting on it (`on_shutdown():wait()`) gets to finish its cleanup, and any other run ends with status 130 (SIGINT) or 143 (SIGTERM); a second signal ends the run at once. Runs now drain their timers and tasks (story 030), which had widened the question to every script that leaves one behind. See [Rely on the exit status and a clean shutdown](stories/024-rely-on-exit-status.md) and the [journal entry](../../../_docs/lua-vm-default-env/log/2026-12-06-threads-run-in-lutes-order.md). Decision in Jira: [NEOC-560](https://flying-dice.atlassian.net/browse/NEOC-560).

### Lute compatibility

Raised and answered one slice at a time, when a slice runs into them (see [story 030](stories/030-run-my-lute-project-unchanged.md)).

The READMEs that disagreed with the code were corrected on 2026-12-02: the native prompt shows `(my_lib.dylib)`; what `neoc.json` holds; bare names are not checked; `.tgz` and the `entry` key are accepted; `neoc init` writes a relative path inside the checkout and a pinned git dependency elsewhere; Windows native modules are unsupported (its default `cpath` is `./?.dll`, which nothing can use).

## Reference Links

- [neoc README](../README.md) and the [native module README](../../neoc-module/README.md)
- [Examples](../../../examples/README.md)
- `flying-dice/dcs-studio`'s `rust-dll` template, the model for the Rust project kinds
