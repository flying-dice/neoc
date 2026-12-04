# Granting a script a module

Allow the module by its exact name. For a repeatable run in CI, specify the capabilities the script needs and disable prompting:

```sh
neoc run --no-prompt --allow lib:base64 -e 'print(require("lib:base64").encode("hello"))'
```

This prints `aGVsbG8=`. For multiple modules, repeat `--allow` or use a comma-separated list. To keep a project’s choice, put names in the `allow` array of its `neoc.json`. Review those entries when running someone else’s project. A grant gives the script the full capability of that module. Granting `std:fs`, for example, allows filesystem operations with the process’s rights.

Loading your own Luau helper requires no prompt. If that helper imports a protected module, the permission check still applies. At a terminal neoc can ask at first use. With `--no-prompt`, a missing permission yields an error naming the module and call site.

[Journal: where grants live](log/2026-12-04-who-approves-a-new-dependency.md) · [CLI permission choices](../../crates/neoc/requirements/designs/001-permission-prompt-and-refusal.md)
