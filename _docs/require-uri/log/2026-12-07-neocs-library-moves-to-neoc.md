# 2026-12-07 · neoc's library moves to `@neoc/*`

neoc's 44 built-in modules are now required as `@neoc/<name>`, beside Lute's `@std/*`. `std:fs` is `@neoc/fs` and `lib:json` is `@neoc/json`; no two modules shared a name, so every old name has exactly one new one.

It holds for `neoc run`, `-e`, packages, compiled executables, `neoc` workers and NeoCloud apps, from story 030's slice M5 on:

- `@neoc` is a path for Luau's require-by-string, like `@std` and `@lute`. neoc mounts it itself, before it reads any `.luaurc` or `.config.luau`, so a project's own `neoc` alias, in any case, never shadows it. A module required twice is the same table.
- A grant names the module as it is required: `--allow @neoc/fs`, `NEOC_ALLOW=@neoc/fs`, `"allow": ["@neoc/fs"]` in `neoc.json`, and `"apis": ["@neoc/json"]` in `neocloud.json`. A refusal names it the same way.
- The old names are gone, with no alias. `require("std:fs")` fails and says `std:fs is now @neoc/fs`. `--allow std:fs` stops the run before it starts, saying the same.
- A name below `@neoc` that is no module, such as `@neoc/jsn`, is an error that lists the closest names, as an unknown `lib:` name was.
- The built-ins are no longer entries of `package.preload`. Code that looked a module up there finds nothing.
- NeoCloud's control API takes the module in a path segment, so a client percent-encodes it: `POST /api/apps/<app>/grants/%40neoc%2Fjson`. The console's Environment page shows the built-ins as one `neoc` group.

```sh
neoc run --no-prompt --allow @neoc/base64 -e 'print(require("@neoc/base64").encode("hello"))'
# aGVsbG8=
neoc run --no-prompt -e 'require("std:fs")'
# ... std:fs is now @neoc/fs
```

In practice, rename every `require("std:<name>")` and `require("lib:<name>")` to `require("@neoc/<name>")`, and every grant with it: `neoc.json`'s `allow`, `--allow`, `NEOC_ALLOW`, CI and Dockerfiles, and `neocloud.json`'s `apis` (NeoCloud then holds a release that asks for `@neoc/*` until the new names are granted). Error ops and generated type names follow the module name: `@neoc/fs.read`, `neoc_fs_FsError`. [Story 018](../../../crates/neoc/requirements/stories/018-use-built-in-modules.md) · [Story 030, M5](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) · [Decision 029](../../../crates/neoc/requirements/decisions/029-neocs-own-library-lives-under-neoc-and-stays-reference-first.md) · [Resolver](../../../crates/neoc-vm-core/src/luau_require.rs)
