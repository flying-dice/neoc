---
type: decision
decided_on: 2026-12-06
---

# Native modules are required through Luau aliases

Decided by the product owner, 6 December 2026. A third-party native module (a Rust `.so`/`.dylib`) is required the way any module is under require-by-string ([decision 027](027-resolve-modules-by-luau-require-by-string.md)): a `.luaurc` or `.config.luau` alias, or a relative path, names it, and where a `.luau` file would resolve, a native library resolves too (`require("@simd_json")`, `require("./native/simd_json")`). There is no neoc-only search path and no bare name through `package.cpath`. A native module is granted by its library's own name (`simd_json`, as [decision 021](021-native-grants-record-the-name-only.md) has it), not by the alias that reached it. `@neoc`, `@lute`, `@std` and `@batteries` stay reserved; third-party modules (the `neoc-vnd-*` repositories included) never take an `@neoc` name.

The bare-name lookup through `package.cpath` and `LUA_CPATH` was retired in NEOC-728 (breaking): `neoc run`, `neoc
compile` and compiled executables find a native library only through an alias or a path, a bare name that finds
nothing says how to alias it, a package (folder, `.zip`, `.tar.gz`) carries no library, and no embedder can give
library templates. NeoCloud's operator install through its node's `LUA_CPATH` is retired with it, by the owner's
decision of 8 December 2026: NeoCloud apps load no native module until they carry their own in an `.app.ntar`
(NEOC-768; NeoCloud's decision 040).

## Rationale

One rule for Luau and native files keeps require-by-string the only lookup, as Lute's users know it, and aliases already let a project say where its native libraries are.

## Amended by decision 041 (8 December 2026)

`@neocloud` is reserved alongside `@neoc`, `@lute`, `@std` and `@batteries`: NeoCloud's built-in modules are `@neocloud/*` (`@neocloud/http`), replacing the `neocloud:` names ([NEOC-751](https://flying-dice.atlassian.net/browse/NEOC-751)). A native package's aliases are written into the project's root `.luaurc` after installing and into an app's archive by the build ([design 009](../designs/009-app-archives-and-native-packages.md)).

## Related

- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Story: [Run my Lute project on neoc unchanged](../stories/030-run-my-lute-project-unchanged.md)
