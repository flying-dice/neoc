# What to pass to require in neoc

Use a namespaced name for a built-in, such as `require("lib:base64")`. Use a dotted name for your own code: `require("format.slug")` searches for `format/slug.luau` under the default script lookup root. For a loose script invoked by path, that root is the **working directory**, even when the entry script is in a subdirectory. A second import of the same name returns the value cached in `package.loaded`.

`package.path` controls Luau file lookup. `package.cpath` controls native library lookup. Use names in `require` and put directories in the search templates. A slash in `require("../format/slug")` is rejected. [Native module example](../extending-vm/neoc.md)

A standalone neoc process has no NeoCloud resource resolver. When writing code for both products, pass a store or a function into the shared Luau module. Resolve an address such as `kv://directory/contacts` in the NeoCloud entry point that knows its provider and permissions.

[Journal: resolving a name or an address](log/2026-12-04-name-a-module-or-a-resource.md) · [File lookup order](../../crates/neoc/requirements/stories/008-require-my-own-luau-files.md)
