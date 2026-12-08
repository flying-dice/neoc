---
type: story
importance: "Must have"
---

# Install a published Luau package

As a Lute user, I want to install a Luau package someone else published, with a dependency of its own, using the Lute I already use, so that the same entry point runs unchanged on neoc and gives the same value.

## Acceptance criteria

- In an empty project whose `loom.config.luau` names one published package at a pinned release, the pinned Lute's `lute pkg install` installs that package and its transitive dependency, each under `Packages/<name>@<rev>`. The generated `loom.lock.luau` lists the package under `packages` and its dependency only as that package's dependency.
- With the app's own `.luaurc` aliasing the installed folders from that lockfile, one unchanged entry point that calls a function of the package and a pure function from the transitive dependency's installed files prints the same output under `lute run` and `neoc run`. A second, independent fresh install in another project gives the same lockfile and the same output.
- The value comes from the installed transitive files, not from anything either runtime carries: changing the installed file changes the value, identically on both runtimes.
- With the transitive package's folder removed, both runtimes fail without printing the value, and the error names the import and the locked folder that is missing. The package guide tells the reader to run `lute pkg install` again.

**Status today:** met on Linux x86-64 with Lute 1.0.0 (Alpha A2). Criterion 4's error is the text both runtimes give for an unresolved alias folder (`could not resolve child component "Lute@v1.0.0"`); neither suggests the reinstall, which the guide does.

- **Pinned inputs:** [FlipbookBatteries](https://github.com/flipbook-labs/flipbook-batteries) `v0.9.0` (commit `ae6ffc6ba92616714cf4c90034a4242e3fac601b`), which depends on [Lute](https://github.com/luau-lang/lute) `v1.0.0` (commit `a4fbce2b78fe307878c2dfe594e753c33a574836`). The entry calls `@flipbook/src/find` and `@lutepkg/batteries/base64` (an alias neither runtime defines, so a built-in copy cannot stand in).
- **Check:** `scripts/lute.sh run spec/run.luau neoc --file test_038` ([spec](../../../../spec/neoc/test_038_install_a_published_package.luau)). It needs github.com (`SPEC_SKIP_NETWORK=1` skips it, saying so). The spec harness runs children under `/bin/sh`, so on stock native Windows it stops before any case; Linux (WSL) passes.
- **Not covered:** macOS and Linux arm64, and a package that requires its dependency by name itself.

## Related

- Story: [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md)
- Story: [Publish a native package](035-publish-a-native-package.md)
- Guide: [Packages in neoc](../../../../_docs/packages/neoc.md)
