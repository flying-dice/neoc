# What to pass to require in neoc

Use `@neoc/<name>` for one of neoc's built-in modules, such as `require("@neoc/base64")`. `@neoc` is a mount neoc owns, like `@std` and `@lute`: a project's own `neoc` alias never shadows it. The former `std:` and `lib:` names are gone; `require("std:fs")` fails and says `std:fs is now @neoc/fs` ([journal](log/2026-12-07-neocs-library-moves-to-neoc.md)). Use a dotted name for your own code: `require("format.slug")` searches for `format/slug.luau` under the default script lookup root. For a loose script invoked by path, that root is the **working directory**, even when the entry script is in a subdirectory. A second import of the same name returns the value cached in `package.loaded`.

A name that starts with `./`, `../` or `@` is a path, resolved the way Luau and Lute resolve it: `require("./format/slug")` is relative to the requiring file, not the working directory. `require("@std/json")` gives you Lute's own JSON library, embedded unchanged. A path cannot climb above the folder the script runs in.

```sh
neoc run --no-prompt -e 'local json = require("@std/json"); print(json.serialize(json.deserialize("[1, null]")))'
# [1, null]
```

`require("@lute/<name>")` gives you one of Lute's native modules, built into neoc: `@lute/process`, `@lute/system`, `@lute/fs`, `@lute/io`, `@lute/time`, `@lute/task`, `@lute/crypto`, `@lute/net` (and `@lute/net/client`, `@lute/net/server`), `@lute/vm` and `@lute/luau`. Each needs a grant by that name, including when another `@std` module loads it. `@std/path` needs `@lute/system` and `@lute/process`. Three grants reach beyond the script's folder: `@lute/net` opens listeners and outbound connections, `@lute/vm` runs a child with all of the parent's grants, and `@lute/luau`'s `resolveModule` can test for `.luau` files anywhere on disk, which `require` itself cannot. [Granting `@lute/*` modules](../permissions/neoc.md)

`package.path` controls Luau file lookup by name. `package.cpath` controls native library lookup. A slash in a name that is not a path, such as `require("format/slug")`, is rejected. [Native module example](../extending-vm/neoc.md)

A standalone neoc process has no NeoCloud resource resolver. When writing code for both products, pass a store or a function into the shared Luau module. Resolve an address such as `kv://directory/contacts` in the NeoCloud entry point that knows its provider and permissions.

[Journal: neoc's library moves to @neoc/*](log/2026-12-07-neocs-library-moves-to-neoc.md) · [Journal: what @lute/net, @lute/vm and @lute/luau trust](../permissions/log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: paths and Lute's library](log/2026-12-06-require-by-path-and-lutes-library.md) · [Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [File lookup order](../../crates/neoc/requirements/stories/008-require-my-own-luau-files.md)
