# {{name}}

A neoc app.

```sh
neoc run main.luau                              # prints a greeting
neoc run --allow lib:test greet.test.lua        # the test
```

`neoc.json` lists the modules the app may load (`allow`). It loads none: add `"lib:http"`, `"std:fs"`, and so on as it
needs them. Other Luau files are found by `require("greet")` (`./greet.luau`, or `./greet/init.luau`).
