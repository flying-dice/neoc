---
type: decision
decided_on: 2026-12-08
---

# An app ships as one `.app.ntar` per target, carrying its native dependencies

Decided by the product owner, 8 December 2026 ([NEOC-748](https://flying-dice.atlassian.net/browse/NEOC-748)). NeoC and NeoCloud follow one workflow. Dependencies are resolved for a target only when an app is built; nothing resolves or fetches them when it runs. The expected use is defined first and only the tooling it needs is built.

**Three kinds.**

- A **package** is Luau source with a manifest of its dependencies, at a pinned revision. A vanilla Lute package is a package. A Luau library that uses a native package names it as a dependency and never ships its binaries.
- A **native package** is a package whose releases publish a prebuilt binary per target, each with its sha256, as release artifacts; its README says how to fetch one. The GitHub publisher uses the release archive and checksum names. A separate manifest listing binary URLs remains deferred. Its native module is built against the Luau and mlua binding ABI only, never against NeoC's built-in modules, and is republished when that ABI changes.
- A **bundled package** is an app built for one target: `<name>-<version>-<target>.app.ntar`, an uncompressed tar of the app's Luau, its packages and their binaries for that target, with no runtime inside, like a Java JAR. It is run, never depended on. `neoc compile` wraps NeoC around one to make an executable.

**The build is the only gate.** The project names the NeoC release it targets and its targets (`linux_x64`, `linux_arm64`, `macos_arm64`, `windows_x64`). For each target the build writes one `.app.ntar` or none: it refuses a package with no binary for the target (there is no building from source), a binary whose checksum differs from the sha256 the developer gave for it, one of the wrong format or architecture, one built for another ABI than the targeted NeoC's, and one that links a library outside the target's system base. It records every built-in module the app and its packages require, warns when one is deprecated, and writes the same bytes for the same inputs. A written app is sealed.

**Developing is manual** ([NEOC-759](https://flying-dice.atlassian.net/browse/NEOC-759)). The developer aliases packages in the app's `.luaurc` and fetches each native library by following its README (design 009). The build keeps those aliases, uses this machine's libraries offline, and takes another target's from a file or URL the developer passes with its sha256.

**One check before running.** The app's manifest records its target, ABI, entry, grants and the built-in modules it requires, with the package that requires each. There is no host flag. Any runtime that starts an app (`neoc run`, a NeoCloud node, a later host) checks the target, the ABI and that it provides every listed built-in module, and refuses with a plain message otherwise. Under `neoc run` the grants are a request confirmed once ([decision 019](019-a-packages-allow-list-is-a-request.md)); NeoCloud applies its per-app grants.

**Built-in modules** come with the runtime and are versioned with it: `@neoc/*` everywhere and `@neocloud/*` on NeoCloud, which replaces the `neocloud:` names. The former `vnd:` modules are external packages.

**Windows** is an app target, and a pure-Luau app builds for it. Native modules on Windows stay out of scope ([decision 009](009-support-native-modules-on-linux-and-macos-only.md)), so an app with a native dependency is refused for that target.

**Not done:** resolving or fetching at run time, a second package manager, a tool that writes aliases or fetches binaries while developing, a general-purpose publishing service (the GitHub author commands use tagged GitHub Releases), `package.cpath`, `LUA_CPATH` or a global directory, an operator install step, one archive for several targets, depending on an app, a host flag.

## Rationale

What ran on the developer's machine is what runs everywhere: one sealed file per target, checked once when built and once when started, the same way in NeoC and NeoCloud. Recording which built-in modules each app and package uses lets a module be deprecated knowing who depends on it.

## Evidence

Released neoc 0.3.0, unchanged, runs an unpacked app folder whose packages and native libraries resolve through one root `.luaurc`, with `fast_hash` and simd_json's published v0.1.0 release. The build, release and admission checks are demonstrated by a Python prototype, not by neoc or NeoCloud: [`tooling/packaging-poc`](../../../../tooling/packaging-poc/README.md) ([transcript](../../../../tooling/packaging-poc/transcript.txt)).

## Related

- Amends: [012](012-ship-as-a-bundle-or-a-package.md), [014](014-read-packages-into-memory-under-limits.md), [023](023-neoc-works-offline-and-needs-no-toolchain.md), [033](033-native-modules-are-required-through-luau-aliases.md)
- Design: [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- Stories: [Ship an app for each target](../stories/033-ship-an-app-for-each-target.md), [Run an app archive](../stories/034-run-an-app-archive.md), [Publish a native package](../stories/035-publish-a-native-package.md)
