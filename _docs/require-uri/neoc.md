# What to pass to require in neoc

Use a namespaced name for a built-in, such as `require("lib:base64")`. Use a dotted name for your own code: `require("format.slug")` searches for `format/slug.luau` under the default script lookup root. For a loose script invoked by path, that root is the **working directory**, even when the entry script is in a subdirectory. A second import of the same name returns the value cached in `package.loaded`.

A name that starts with `./`, `../` or `@` is a path, resolved the way Luau and Lute resolve it: `require("./format/slug")` is relative to the requiring file, not the working directory. `require("@std/json")` gives you Lute's own JSON library, embedded unchanged.

Where `..` and the search for `.luaurc` and `.config.luau` stop depends on where the path starts. This is a rule for resolving paths, not a limit on which files a script can read:

- **Relative paths inside the working directory.** From a script run by a relative path inside the folder neoc runs in (`neoc run main.luau`, `neoc run tools/x.luau`), `..` and the configuration search stop at that folder.
- **Relative paths that start above it.** From a script run by a path that starts with `..` (`neoc run ../project/main.luau`, a sibling project), they climb as far as the outermost `..` the path names, and stop. Here that is the working directory's parent, so the search reads `../project/.luaurc` and then `../.luaurc`. It never reads the working directory's own `.luaurc`, which is not above the script. A require that would climb higher is refused with `could not get parent of "..": neoc does not resolve a path above its leading ".." yet`. An `init.luau` there (`neoc run ../init.luau`) requires its neighbours from its own folder. To use the configuration of folders further up, run the script by its absolute path. Lute makes such a path absolute first; neoc will too ([known difference](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)).
- **Not a fence.** Neither stopping point limits what a script can read: an alias whose value is absolute (`"/opt/luau"`) and an absolute `package.path` template still read files anywhere on disk.
- **Absolute paths.** From a script run by an absolute path (`neoc run /home/me/project/main.luau`), or below an absolute alias, `..` and the configuration search climb to the file system's root, as in Lute: `/`, or on Windows the drive's root (`C:\`) or a network share. They read the configuration there and stop.
- **Compiled executables.** A compiled executable takes the Luau files it carries from itself, and looks for any other as a script run from the working directory does. So a `./` path, the working directory's `.luaurc` and its aliases all read the disk.
- **Packages.** A folder, `.zip` or `.tar.gz` run with `neoc run` is read into memory, and its `require` sees only its own files. An absolute path, `..` past its root and an absolute `package.path` find nothing outside it. A package carries no hidden files, so it has no `.luaurc` of its own. A NeoCloud app is confined to its bundle in the same way.

```sh
neoc run --no-prompt -e 'local json = require("@std/json"); print(json.serialize(json.deserialize("[1, null]")))'
# [1, null]
```

`require("@lute/<name>")` gives you one of Lute's native modules, built into neoc: `@lute/process`, `@lute/system`, `@lute/fs`, `@lute/io`, `@lute/time`, `@lute/task`, `@lute/crypto`, `@lute/net` (and `@lute/net/client`, `@lute/net/server`), `@lute/vm` and `@lute/luau`. Each needs a grant by that name, including when another `@std` module loads it. `@std/path` needs `@lute/system` and `@lute/process`. Three grants reach beyond the script's folder: `@lute/net` opens listeners and outbound connections, `@lute/vm` runs a child with all of the parent's grants, and `@lute/luau`'s `resolveModule` can test for `.luau` files from any path the script names, where `require` starts only from the requiring file. [Granting `@lute/*` modules](../permissions/neoc.md)

`package.path` controls Luau file lookup by name. `package.cpath` controls native library lookup. A slash in a name that is not a path, such as `require("format/slug")`, is rejected. [Native module example](../extending-vm/neoc.md)

A standalone neoc process has no NeoCloud resource resolver. When writing code for both products, pass a store or a function into the shared Luau module. Resolve an address such as `kv://directory/contacts` in the NeoCloud entry point that knows its provider and permissions.

[Journal: an absolute path climbs to its root](log/2026-12-07-an-absolute-path-climbs-to-its-root.md) · [Journal: what @lute/net, @lute/vm and @lute/luau trust](../permissions/log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: paths and Lute's library](log/2026-12-06-require-by-path-and-lutes-library.md) · [Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [File lookup order](../../crates/neoc/requirements/stories/008-require-my-own-luau-files.md)
