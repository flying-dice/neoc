# 2026-12-06 · A path finds files relative to the requiring file, and @std is Lute's library

neoc is becoming a drop-in replacement for [Lute](https://github.com/luau-lang/lute). From this change, `require` with a name starting `./`, `../` or `@` follows Luau's require-by-string rules: `./` and `../` are relative to the file that calls `require`, `.luaurc` and `.config.luau` aliases apply, and `@std/*` is Lute's own Luau library, pinned at v1.0.0 and embedded unchanged. A dotted name such as `require("format.slug")` still searches `package.path` from the working directory, so the two can differ for a script in a subfolder.

It holds for `neoc run` with files on disk. A path cannot climb above the folder the script runs in, where Lute, which resolves from the file's absolute path, would follow it. Only Lute's pure-Luau modules work yet; one that needs a native `@lute/*` module, such as `@std/fs`, fails to load. `newproxy` and `utf8` are now in every script's environment, because Lute's `@std/json` needs them.

The output is Lute's at the pinned release, spaces included: `json.serialize(json.deserialize('[1, null]'))` gives `[1, null]`. [Feature: Use Lute's JSON library unchanged](../../../crates/neoc/features/031-use-lutes-json-library-unchanged.feature) · [Story 031](../../../crates/neoc/requirements/stories/031-use-lutes-json-library-unchanged.md)

Superseded in part on 2026-12-07: this describes where relative `..` stops, not a limit on reading. A script run by an absolute path climbs to the file system's root, and an absolute alias reads anywhere. [An absolute path climbs to its root](2026-12-07-an-absolute-path-climbs-to-its-root.md)
