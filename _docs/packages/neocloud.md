# Packages in a NeoCloud app

While you develop, packages work as they do for neoc: name them in `loom.config.luau`, run `lute pkg install`, alias them in `.luaurc`, and fetch any native module's library by following its README ([packages in neoc](neoc.md)). Run and test the project with `neoc run`.

NeoCloud's own modules are NeoCloud-only. They are being renamed from `neocloud:<name>` to `@neocloud/<name>`, a reserved name a package can't define ([NEOC-751](https://flying-dice.atlassian.net/browse/NEOC-751)). A package that requires one works only in NeoCloud, so its README should say so.

NeoCloud's side of deploying an app with packages is built: a node takes the same sealed `.app.ntar` that `neoc build` writes for its target, with the app's packages and native libraries inside, admits it before any of the app runs, and resolves and fetches nothing itself ([decision 041](../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md), [NeoCloud story 040](../../crates/neocloud/requirements/stories/040-deploy-a-sealed-app.md)). Its checks run against archives sealed by the shared writer; an archive from the released `neoc build` is the next thing to try.
