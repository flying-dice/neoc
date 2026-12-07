# What to pass to require in neoc

Use a namespaced name for a built-in, such as `require("lib:base64")`. Use a dotted name for your own code: `require("format.slug")` searches for `format/slug.luau` under the default script lookup root. For a loose script invoked by path, that root is the **working directory**, even when the entry script is in a subdirectory. A second import of the same name returns the value cached in `package.loaded`.

A name that starts with `./`, `../` or `@` is a path, resolved the way Luau and Lute resolve it: `require("./format/slug")` is relative to the requiring file, not the working directory. `require("@std/json")` gives you Lute's own JSON library, embedded unchanged.

How far up a path can climb depends on where it starts:

- **Relative paths.** A script run by a relative path (`neoc run main.luau`), and every file it reaches from there, stays below the folder neoc runs in. `..` cannot climb above that folder, and the search for `.luaurc` and `.config.luau` stops there.
- **Absolute paths.** A script run by an absolute path (`neoc run /home/me/project/main.luau`), and an alias whose value is absolute (`"/opt/luau"`), sit below the file system's root, as in Lute. `..` and the configuration search climb as far as `/` (on Windows, the drive's root such as `C:\`, or a network share), read the configuration there, and stop.
- **Packages.** A package, and so a compiled executable, reads only its own files, wherever it runs.

```sh
neoc run --no-prompt -e 'local json = require("@std/json"); print(json.serialize(json.deserialize("[1, null]")))'
# [1, null]
```

`require("@lute/<name>")` gives you one of Lute's native modules, built into neoc: `@lute/process`, `@lute/system`, `@lute/fs`, `@lute/io`, `@lute/time`, `@lute/task`, `@lute/crypto`, `@lute/net` (and `@lute/net/client`, `@lute/net/server`), `@lute/vm` and `@lute/luau`. Each needs a grant by that name, including when another `@std` module loads it. `@std/path` needs `@lute/system` and `@lute/process`. Three grants reach beyond the script's folder: `@lute/net` opens listeners and outbound connections, `@lute/vm` runs a child with all of the parent's grants, and `@lute/luau`'s `resolveModule` can test for `.luau` files from any path the script names, where `require` starts only from the requiring file. [Granting `@lute/*` modules](../permissions/neoc.md)

`package.path` controls Luau file lookup by name. `package.cpath` controls native library lookup. A slash in a name that is not a path, such as `require("format/slug")`, is rejected. [Native module example](../extending-vm/neoc.md)

A standalone neoc process has no NeoCloud resource resolver. When writing code for both products, pass a store or a function into the shared Luau module. Resolve an address such as `kv://directory/contacts` in the NeoCloud entry point that knows its provider and permissions.

[Journal: an absolute path climbs to its root](log/2026-12-07-an-absolute-path-climbs-to-its-root.md) · [Journal: what @lute/net, @lute/vm and @lute/luau trust](../permissions/log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: paths and Lute's library](log/2026-12-06-require-by-path-and-lutes-library.md) · [Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [File lookup order](../../crates/neoc/requirements/stories/008-require-my-own-luau-files.md)
