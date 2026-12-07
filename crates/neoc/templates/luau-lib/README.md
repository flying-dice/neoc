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
