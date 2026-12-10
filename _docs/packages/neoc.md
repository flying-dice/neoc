# Packages in neoc

Install a public GitHub package from your project directory. A pinned name selects the specified release or source revision. An unversioned repository name selects its latest GitHub Release.

```sh
neoc install flipbook-labs/flipbook-batteries@v0.9.0
neoc run --allow @lute/fs,@lute/process,@lute/system main.luau
neoc build
```

This installs the package and its dependencies under `Packages/`, records the direct dependency in `loom.config.luau`, and adds aliases to `.luaurc`. Existing aliases keep their meaning. The direct alias comes from the Luau package's name or the native library's name. For this release use `require("@FlipbookBatteries/src/find")`. Its Lute dependency remains accessible at `./Packages/Lute@v1.0.0`. The built-in runtime namespaces keep their existing meaning. [Named installation](log/2026-12-10-install-before-sealing.md)

An existing Loom dependency can keep its GitHub clone URL spelling, including a trailing `.git/` and differences in owner or repository case. If installation finds a shared package directory whose contents differ, it reports the conflict before changing the project. [Installer retry and rollback](log/2026-12-10-reuse-existing-package-pins.md)

The short names `FlipbookBatteries` and `hyper` select FlipbookBatteries v0.9.0 and flying-dice/neoc-vnd-hyper v0.1.1. For other packages, use `owner/repository[@version]`. For a native package, pass `--target linux_x64`, `linux_arm64` or `macos_arm64` when sealing for a different platform. Installing grants nothing.

Install keeps generated Loom manifests and alias settings within the 256 KiB limit used on the next install. It can write compact JSON to preserve a large alias file. If adding the dependency would exceed the limit, the original project stays usable. [Configuration size on reinstall](log/2026-12-10-retry-large-project-configurations.md)

If the filesystem denies a write during installation, correct access to the path named in the error and retry. If the filesystem also prevents rollback, the error lists every failed restore and the recovery directory. Compare any affected settings with the retained `<filename>.original` file before retrying. [Recover an interrupted package install](log/2026-12-10-recover-after-filesystem-errors.md)

When a project already uses `.config.luau` for its Luau settings, installation adds the new aliases to that active configuration so its existing aliases continue to resolve.

For JSON `.luaurc` files, put the opening `{` and first double-quoted key before any comment so `neoc run` recognizes JSON. `neoc build` accepts leading `//` and `/* … */` comments and carries the original file bytes. When `neoc install` adds aliases to such a file, it writes JSON that `neoc run` can read.

`neoc install` also fetches missing dependencies already declared in the project manifest. In a fresh `neoc init --kind app` project this includes the matching editor definitions. Release tags contain just the definitions. For development commits, the installer keeps their `tooling/neoc-types/types/` subtree at the paths your editor expects.

For repeated installs, set `GH_TOKEN` or `GITHUB_TOKEN` to use GitHub's authenticated quota for public release metadata. `neoc` uses the first nonempty variable in that order. It sends the credential only to the standard `https://api.github.com` release endpoint. Source archives, release assets, API overrides and redirects to another origin receive no credential. With neither variable set, installation uses GitHub's anonymous quota. [Observed rate limit and request checks](log/2026-12-10-authenticate-release-lookups.md)

### Windows x86-64

On stock Windows x86-64, download `neoc-x86_64-pc-windows-gnu.exe` and `SHA256SUMS` from the explicitly selected `v0.4.0-alpha.2` prerelease. From the download directory, run `Get-FileHash -Algorithm SHA256 .\neoc-x86_64-pc-windows-gnu.exe` and compare the result with the entry for this executable in `SHA256SUMS`. This build runs pure-Luau packages with only Windows system directories on PATH. The stable v0.3.3 download still requires MinGW's `libstdc++-6.dll`. [Alpha.2 release](https://github.com/flying-dice/neoc/releases/tag/v0.4.0-alpha.2) · [Published binary checks](log/2026-12-10-alpha2-published-platforms.md)

## Installation with Lute

The following manual workflow works for existing Loom projects. Its example uses [neoc-rc](https://github.com/flying-dice/neoc-rc) at commit `7c95ac4`.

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

## A worked example from a published package

A package someone else published, with a dependency of its own, run unchanged on Lute and neoc ([journal](log/2026-12-08-a-published-package-installs-and-runs-on-both-runtimes.md)). Pinned inputs:

| Package | Pin | Commit |
|---|---|---|
| [FlipbookBatteries](https://github.com/flipbook-labs/flipbook-batteries) | `v0.9.0` | `ae6ffc6ba92616714cf4c90034a4242e3fac601b` |
| [Lute](https://github.com/luau-lang/lute), FlipbookBatteries' dependency | `v1.0.0` | `a4fbce2b78fe307878c2dfe594e753c33a574836` |

`loom.config.luau` names only the first; Loom installs the second beside it and records the link in `loom.lock.luau`:

```luau
return {
	package = {
		name = "myapp",
		version = "0.1.0",
		dependencies = {
			FlipbookBatteries = { rev = "v0.9.0", source = "https://github.com/flipbook-labs/flipbook-batteries", sourceKind = "github" },
		},
	},
}
```

After `lute pkg install` the lock's `installPath` values are the folders to alias. Name the dependency's alias yourself: Loom calls it `Lute`, and `@Lute` is `@lute`, the runtime's own, on both runtimes.

```json
{ "aliases": { "flipbook": "./Packages/FlipbookBatteries@v0.9.0", "lutepkg": "./Packages/Lute@v1.0.0" } }
```

```luau
local find = require("@flipbook/src/find")           -- the outer package
local base64 = require("@lutepkg/batteries/base64")  -- the transitive package's own file
print("flipbook.find", #find("./data", "%.txt$"))
print("base64", buffer.tostring(base64.encode(buffer.fromstring("loom"))))
```

```sh
lute run main.luau
neoc run --allow @lute/fs,@lute/process,@lute/system main.luau
```

Both print `flipbook.find	2` (for a `data/` folder with two `.txt` files) and `base64	bG9vbQ==`.

What was checked ([story 038](../../crates/neoc/requirements/stories/038-install-a-published-luau-package.md)), each on Lute 1.0.0 and on neoc:

- **Two independent fresh installs** (two empty projects, each running `lute pkg install` itself, the entry unchanged): the same lockfile, the same entry bytes and the same output on both runtimes.
- **Value from the installed file** (one more fresh project): changing `Packages/Lute@v1.0.0/batteries/base64.luau` changes the value on both runtimes, so neither runtime's own copy supplies it.
- **Transitive package absent** (one more fresh project, `Packages/Lute@v1.0.0` removed): both fail and print nothing. The error names the import and the locked folder: `error requiring module "@lutepkg/batteries/base64": could not resolve child component "Lute@v1.0.0"`. Neither runtime says what to do; run `lute pkg install` in the project again to restore the folder.

Limits:

- `require("@flipbook")` loads all of FlipbookBatteries, including `watch`, which needs `@lute/task`. Require the entry you use (`@flipbook/src/find`).
- FlipbookBatteries doesn't use its own Lute dependency; the entry above reads that package's file itself, so the installed transitive folder is what is tested. A package that requires its dependency by name works the same way, with your `.luaurc` aliasing that name ([packages that use other packages](#packages-that-use-other-packages)); that case was not run.
- Only the Linux x86-64 pair was run. The check is `scripts/lute.sh run spec/run.luau neoc --file test_038` ([`test_038_install_a_published_package.luau`](../../spec/neoc/test_038_install_a_published_package.luau)). It needs github.com (`SPEC_SKIP_NETWORK=1` skips it) and also pins the SHA-256 of four installed files. The spec harness is POSIX: it runs every child under `/bin/sh`, so on stock native Windows it stops before any case. It passed on Linux under WSL.

## A package that uses a native module

Lute's installer fetches source, not binaries. For a native module (a `.so` on Linux, a `.dylib` on macOS), follow the commands in its README: they download the release archive for your machine, check its `.sha256` and rename the library into `native/`. For example, see [simd_json's "Get the library"](https://github.com/flying-dice/neoc-vnd-simd-json#get-the-library). Then alias the library and grant it by its file name, not the alias:

```json
{ "aliases": { "rc": "./Packages/rc@7c95ac434aea60690c2df17f87e2737b513eba48", "simd_json": "./native/simd_json" } }
```

```sh
neoc run --allow simd_json,@lute/fs,@lute/process,@lute/system main.luau
```

Each machine fetches its own library, so don't commit `native/`. Native modules aren't supported on Windows. Pure-Luau packages run there on Lute. For a Windows neoc binary, check the release's stock Windows result. [Windows release evidence](log/2026-12-10-windows-release-runtime.md)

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

## Seal the installed project

Run `neoc build` from the app directory. The archive in `dist/` contains its installed Luau source and checked native libraries for the selected target. The sealer reads local inputs and the published app runs offline. [App archives and native packages](../../crates/neoc/requirements/designs/009-app-archives-and-native-packages.md)

## Share a library on GitHub

The public Luau fixture installs with `neoc install flying-dice/neoc-qualification-luau@v0.1.0`. Its tagged source exposes the library as `@greeting`. [Hosted publishing and clean installation](log/2026-12-10-public-package-release-qualification.md)

Start with `neoc init greeting --kind luau-lib`, then run the example in the new directory. Review the files and commit them in a Git repository rooted there. The scaffold includes a loadable archive entry and keeps its development aliases out of Git source archives. Authenticate the GitHub CLI with `gh auth login` and configure Git for HTTPS pushes with `gh auth setup-git` or use an existing GitHub SSH origin.

```sh
neoc github share --repo OWNER/greeting --create public
neoc github publish 0.1.0
```

Sharing pushes the committed branch. Omit `--create public` for an existing repository. Use `--create private` for private source sharing. Named installation currently reads public releases. Publishing checks the requested version against `package.version` in `loom.config.luau` and tags the shared revision. To retry an interrupted publish, run the same command at the same commit. Once released, a consumer can run `neoc install OWNER/greeting@v0.1.0` and call `require("@greeting").greet("world")`. [Author workflow](../../crates/neoc/requirements/stories/041-author-a-package.md) · [Publishing evidence](log/2026-12-10-publish-from-a-shared-commit.md)

To offer an early release, set the package version to `0.2.0-beta.1`, commit and share the change, then run `neoc github publish 0.2.0-beta.1`. Testers can install `OWNER/greeting@v0.2.0-beta.1`. Installs without a version keep using GitHub's latest stable release. If you already prepared a draft for that version, inspect it on GitHub before retrying. [Release discovery and retry checks](log/2026-12-10-prerelease-discovery.md)
