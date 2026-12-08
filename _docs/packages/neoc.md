# Packages in neoc

A package is Luau source you install from a Git revision with Lute's package manager. The same package runs unchanged on Lute and neoc. Everything below is a manual step: neoc runs no install or link command of its own, and nothing fetches binaries for you ([design 009](../../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)). The example throughout is [neoc-rc](https://github.com/flying-dice/neoc-rc), whose CI follows these steps in a fresh project on Linux x86-64, Linux arm64 and macOS arm64. The examples pin neoc-rc's commit `7c95ac4` by its full SHA. Its first release, `v0.1.0`, isn't tagged yet; once it is, use `v0.1.0` in its place.

## Use a package

1. Name it in your project's `loom.config.luau`:

   ```luau
   return {
   	package = {
   		name = "myapp",
   		version = "0.1.0",
   		dependencies = {
   			rc = { rev = "7c95ac434aea60690c2df17f87e2737b513eba48", source = "https://github.com/flying-dice/neoc-rc", sourceKind = "github" },
   		},
   	},
   }
   ```

2. Install it with the Lute binary: `lute pkg install`. It writes `Packages/rc@<rev>` and `loom.lock.luau`, and no aliases.
3. Alias it in your project's `.luaurc`. Neither runtime reads `loom.lock.luau`, so `require("@rc")` needs this line:

   ```json
   { "aliases": { "rc": "./Packages/rc@7c95ac434aea60690c2df17f87e2737b513eba48" } }
   ```

   An alias's name is yours to choose: with `"config": "./Packages/rc@7c95ac434aea60690c2df17f87e2737b513eba48"` you write `require("@config")`. Without an alias, `require("./Packages/rc@7c95ac434aea60690c2df17f87e2737b513eba48")` works too. Change the line when you change `rev`.
4. Run it, with the grants the package's README names:

   ```sh
   lute run main.luau
   neoc run --allow @lute/fs,@lute/process,@lute/system main.luau
   ```

Point an alias at the package's entry. Lute 1.0.0 looks for `src/init.luau`, `src/init.lua`, `init.luau`, then `init.lua`, so a package whose only entry is `src/init.luau` is aliased to `./Packages/<name>@<rev>/src`. Keep `Packages/` and `loom.lock.luau` out of version control or in it, as you prefer. `lute pkg install` rewrites both.

## Packages that use other packages

A package's files find their aliases by searching upwards from the package's folder, and reach your `.luaurc`. So your `.luaurc` aliases every name used anywhere in the app: your dependencies, and each name your packages require. A package's README lists the names it requires. neoc-rc's `@rc/simd` requires `@simd_json`, so an app that uses `@rc/simd` also aliases `simd_json`.

Your own code can use any name for a package (`config` above), but a name a package requires must be aliased under exactly that name. It is one set of names for the whole app. Two packages can't use one name for different things, and an app can't hold two revisions of one package.

## A package that uses a native module

Lute's installer fetches source, not binaries. For a native module (a `.so` on Linux, a `.dylib` on macOS), follow the commands in its README: they download the release archive for your machine, check its `.sha256` and rename the library into `native/`. For example, see [simd_json's "Get the library"](https://github.com/flying-dice/neoc-vnd-simd-json#get-the-library). Then alias the library and grant it by its file name, not the alias:

```json
{ "aliases": { "rc": "./Packages/rc@7c95ac434aea60690c2df17f87e2737b513eba48", "simd_json": "./native/simd_json" } }
```

```sh
neoc run --allow simd_json,@lute/fs,@lute/process,@lute/system main.luau
```

Each machine fetches its own library, so don't commit `native/`. Native modules aren't supported on Windows. A pure-Luau package runs there on Lute. neoc 0.3.0's Windows binary doesn't start on a stock machine (it needs MinGW's `libstdc++-6.dll`); the release build is being fixed, so run neoc on Windows from the next release.

## Publish a package

1. **Manifest.** Put a `loom.config.luau` at the root that gives `package.name`, `version` and `dependencies`, as above. The installer reads only `package`.
2. **Entry.** An `init.luau` at the root (or `src/init.luau`). A second entry point is another file beside it: `require("@rc/simd")` is neoc-rc's `simd.luau`. In `init.luau`, `@self/x` reaches a sibling. In other files, `./x` does.
3. **Dependencies by their package names.** Require each dependency by its package name (`require("@simd_json")`), and list those names in the README so users can alias them.
4. **Leave your development `.luaurc` out.** The installer takes the revision's source archive, so a root `.luaurc` would be installed, and it would hide the app's aliases from your files. Add a `.gitattributes`:

   ```
   /.luaurc export-ignore
   ```

   ([journal](log/2026-12-08-a-packages-luaurc-hides-the-apps-aliases.md))
5. **No runtime detection.** Lute and neoc see the same globals, apart from neoc's `package` table, which is being removed ([NEOC-758](https://flying-dice.atlassian.net/browse/NEOC-758)). Don't branch on which runtime is running. Where you need something only neoc offers, such as a native module, offer it as a separate entry point and let users choose by what they require. neoc-rc's `@rc` reads JSON with `@std/json` on both runtimes, and its `@rc/simd` uses simd_json.
6. **Test on both runtimes.** Run your tests with `lute run` and `neoc run` in CI. Install your own commit into a fresh project, as your README says, so the documented steps can't drift ([neoc-rc's CI](https://github.com/flying-dice/neoc-rc/blob/main/.github/workflows/ci.yml)).
7. **Tag a release** (`git tag v0.1.0 && git push origin v0.1.0`). Users pin the tag in `rev`. The installer fetches `<source>/archive/<rev>.zip`, so a tag, a branch or a full commit SHA all work. Only a tag or a SHA is a fixed version.

## Grants your users need on neoc

Lute grants nothing; neoc asks for each capability ([script permissions](../permissions/neoc.md)). List in your README every grant your package needs:

| Your package uses | neoc grant |
|---|---|
| `@std/fs` | `@lute/fs` |
| `@std/process`, `@lute/process` | `@lute/process` |
| `@std/path` | `@lute/system` and `@lute/process` |
| `@std/json` | none |
| a native library `native/<name>.so` | `<name>`, the file name |

## Not there yet

Building an app into one sealed `.app.ntar` per target, and running one, is designed ([decision 041](../../crates/neoc/requirements/decisions/041-an-app-ships-as-one-ntar-per-target.md)) but not built ([NEOC-764 to NEOC-767](https://flying-dice.atlassian.net/browse/NEOC-759)). Until it is, run the project folder.
