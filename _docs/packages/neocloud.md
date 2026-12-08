# Packages in a NeoCloud app

While you develop, packages work as they do for neoc: name them in `loom.config.luau`, run `lute pkg install`, alias them in `.luaurc`, and fetch any native module's library by following its README ([packages in neoc](neoc.md)). Run and test the project with `neoc run`.

NeoCloud's own modules are NeoCloud-only. They are being renamed from `neocloud:<name>` to `@neocloud/<name>`, a reserved name a package can't define ([NEOC-751](https://flying-dice.atlassian.net/browse/NEOC-751)). A package that requires one works only in NeoCloud, so its README should say so.

Deploying an app with packages is not there yet. NeoCloud is to take the same sealed `.app.ntar` that `neoc build` writes for a Linux target, with its packages and native libraries inside, and to resolve and fetch nothing itself ([decision 041](../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md), [NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)). Neither `neoc build` nor NeoCloud's side is built yet, and nobody has yet tried deploying an app that carries installed packages.
