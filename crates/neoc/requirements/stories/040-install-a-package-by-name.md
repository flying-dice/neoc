---
type: story
importance: "Must have"
---

# Install a package by name

As a neoc developer, I want one command to install a Luau or native package by name, so that I can require it in my project without setting up its alias or fetching files by hand.

## Acceptance criteria

- `neoc install <name>` resolves and installs a released Luau package and its dependencies. The project can require the package and keeps its existing aliases.
- The same command installs a prebuilt native artifact for the current supported target. The loader can use it with an explicit grant. Approvals and the existing Windows native restriction apply.

- A fresh install creates a buildable Loom manifest for main.luau. A failed install leaves a working project's files, aliases and grants usable. A permissions failure identifies the project path involved so its owner can correct it and retry. Running and sealing installed dependencies work offline. When adding aliases to JSON settings, the result must fit the same 256 KiB input limit on the next install. Keep the existing project if even compact JSON would exceed it. If a second filesystem failure interrupts rollback, attempt the remaining restores, report each affected path and retain the staging directory with the original settings available for manual recovery.

- A fresh `neoc init --kind app` project acquires its missing editor dependency during install and then runs and seals. A development revision installs only the `tooling/neoc-types/types/` subtree at the scaffold's alias locations.
- Projects with an existing `.config.luau` keep using it, including computed aliases. The installer extends the active configuration. A checked native artifact must export the module's expected `luaopen_` entry before installation.

- Public installation works anonymously. When the caller provides `GH_TOKEN` or `GITHUB_TOKEN`, the release metadata request to the standard GitHub API uses it. The first nonempty value wins in that order. An API override, archive or asset download, and a redirect to another origin must receive no token.

## Source and install contract

Use a public GitHub owner/repository, optionally followed by `@v1.2.3` or `@1.2.3`. Omitting the revision selects GitHub's latest release. A pinned source revision may also be a tag or commit without a release. The short names `FlipbookBatteries` and `hyper` select flipbook-labs/flipbook-batteries v0.9.0 and flying-dice/neoc-vnd-hyper v0.1.1 respectively. Unknown short names give the repository spelling to use.

Install the declared source dependencies recursively using their Loom names and revisions. Put packages under `Packages/<name>@<rev>`. Alias the package's root if it has a root entry, otherwise its src entry or directory. Runtime namespaces keep their built-in meaning. Record the direct dependency in the project's Loom manifest and preserve existing aliases. A name already pointing elsewhere needs the user's choice.

The native-module-release archive names identify native releases. Install the selected target's archive only after checking its .sha256, manifest, declarations, architecture, linkage and embedded ABI. Installation adds no grant. The target defaults to the client platform. A client sealing for another platform can pass `--target` with that platform's name. Windows targets accept Luau packages only.

**Verification.** The pinned releases install, run and seal on Linux x64. Windows x64 installs, runs and seals the Luau package and refuses the native package. The Linux x64 client also installs and seals the published Linux arm64 and macOS arm64 native artifacts. The native runner scenarios run on the matching CI hosts. [Acceptance scenarios](../../features/040-install-a-package-by-name.feature) · [Offline release fixtures](../../tests/support/package_install.rs) · [Linux filesystem fault qualification](../../tests/qualification/040-install-filesystem-faults.feature)

## Related

- [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- [Install a published Luau package](038-install-a-published-luau-package.md)
- [Publish a native package](035-publish-a-native-package.md)
