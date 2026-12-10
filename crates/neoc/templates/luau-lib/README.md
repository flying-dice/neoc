# {{name}}

A Luau library for neoc. A program uses it with `require("{{module}}")` once its folder is on `package.path`
(`package.path = "../{{name}}/?.luau;../{{name}}/?/init.luau;" .. package.path` in the program, or `LUA_PATH`), or by
copying the file next to it.

```sh
neoc run example.luau                      # uses the library
neoc run {{module}}.test.lua               # the test (neoc.json allows @neoc/test)
```

The library is one file, `{{module}}.luau`. A library of several files is a folder: `{{module}}/init.luau` is the
module, and `{{module}}/helpers.luau` is `require("{{module}}.helpers")`. Both forms are found by the default `package.path`.

## Share and publish

The source archive exposes `init.luau` to consumers. Git archive attributes remove development aliases and expand the commit marker in the Loom manifest, which keeps the editor-only neoc-types dependency out of installs. Add runtime dependencies as ordinary entries beside neoc_types. Set `package.version` in `loom.config.luau`. Review the source, commit it at the root of its Git repository and authenticate Git and the GitHub CLI.

```sh
neoc github share --repo OWNER/REPOSITORY --create public
neoc github publish 0.1.0
```

To use an existing repository, omit `--create public`. Consumers run `neoc install OWNER/REPOSITORY@v0.1.0`.
