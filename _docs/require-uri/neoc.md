# What to pass to require in neoc

Use a namespaced name for a built-in, such as `require("lib:base64")`. Use a dotted name for your own code: `require("format.slug")` searches for `format/slug.luau` under the default script lookup root. For a loose script invoked by path, that root is the **working directory**, even when the entry script is in a subdirectory. A second import of the same name returns the value cached in `package.loaded`.

A name that starts with `./`, `../` or `@` is a path, resolved the way Luau and Lute resolve it: `require("./format/slug")` is relative to the requiring file, not the working directory. `require("@std/json")` gives you Lute's own JSON library, embedded unchanged. A path cannot climb above the folder the script runs in.

```sh
neoc run --no-prompt -e 'local json = require("@std/json"); print(json.serialize(json.deserialize("[1, null]")))'
# [1, null]
```

`require("@lute/<name>")` gives you one of Lute's native modules, built into neoc: `@lute/process`, `@lute/system`, `@lute/fs`, `@lute/io`, `@lute/time`, `@lute/task`, `@lute/crypto`, `@lute/net` (and `@lute/net/client`, `@lute/net/server`), `@lute/vm` and `@lute/luau`. Each needs a grant by that name, including when another `@std` module loads it. `@std/path` needs `@lute/system` and `@lute/process`. Three grants reach beyond the script's folder: `@lute/net` opens listeners and outbound connections, `@lute/vm` runs a child with all of the parent's grants, and `@lute/luau`'s `resolveModule` can test for `.luau` files anywhere on disk, which `require` itself cannot. [Granting `@lute/*` modules](../permissions/neoc.md)

`package.path` controls Luau file lookup by name. `package.cpath` controls native library lookup. A slash in a name that is not a path, such as `require("format/slug")`, is rejected. [Native module example](../extending-vm/neoc.md)

A module that raises a table (a typed error such as `{ kind = "not_found" }`) hands that very table to the `pcall` around `require`, so a caller can match on `err.kind`. Lute v1.0.0 turns every non-string module error into the string `unknown error while running module` and loses the value; neoc does not copy that ([evidence: the Lute issue](../../.issues/lute/a-non-string-module-error-loses-its-value.md)). A string or number error gets the module's stack frames after the message, as in Lute; a boolean, nil, function or userdata still reads `unknown error while running module`. Left uncaught, a table error prints its `tostring` at the top level, where Lute prints an empty message.

A module that a path `require` (`./`, `../`, `@alias/`) has found but may not read is not a missing one. neoc stops with a plain string error that names the module and the operating system's reason, such as `could not read module "./secret.luau": permission denied`, and never says the module was not found. Lute v1.0.0 behaves differently: it reads the file as empty and complains that the module returned nothing, which blames the wrong thing; that is a Lute bug and neoc does not copy it ([evidence: the Lute issue](../../.issues/lute/an-unreadable-module-is-read-as-empty.md)). If you rely on a script catching that error, match on `could not read module`. This applies to path requires only: a dotted name looked up through `package.path` (`require("format.slug")`) treats a file it cannot read as not there and tries the next template. Root bypasses file modes and reads such a file normally.

A standalone neoc process has no NeoCloud resource resolver. When writing code for both products, pass a store or a function into the shared Luau module. Resolve an address such as `kv://directory/contacts` in the NeoCloud entry point that knows its provider and permissions.

[Journal: an unreadable module](log/2026-12-07-an-unreadable-module-is-named-not-read-as-empty.md) · [Journal: what @lute/net, @lute/vm and @lute/luau trust](../permissions/log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: paths and Lute's library](log/2026-12-06-require-by-path-and-lutes-library.md) · [Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [File lookup order](../../crates/neoc/requirements/stories/008-require-my-own-luau-files.md)
