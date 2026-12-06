# 2026-12-06 · NEOC_ALLOW grants modules from the environment, and child processes inherit it

`neoc run` now reads `NEOC_ALLOW` from the environment. It names modules exactly as `--allow` does, comma-separated, and the two are combined with `neoc.json`, the trust store and the prompt. Neither replaces the other ([decision 030](../../../crates/neoc/requirements/decisions/030-environment-variables-configure-the-allow-list.md)).

It holds for every run that takes `--allow`: a script, `-e` and a package (a folder or an archive). A compiled executable ignores it, as it ignores `--allow`, and loads only what it was built with. Blanks around a name and empty entries are ignored, so an empty `NEOC_ALLOW` allows nothing. A namespaced name that does not exist (`lib:jsn`) stops the run with an error that names `NEOC_ALLOW`. No environment variable stands for `-A`.

```sh
NEOC_ALLOW=lib:base64 neoc run --no-prompt -e 'print(require("lib:base64").encode("hello"))'
# aGVsbG8=
```

The consequence is that a grant now reaches further than one command. A process inherits its parent's environment, so a `neoc` that a script starts (for example through `@lute/process.run` on `process.execPath()`) is allowed everything `NEOC_ALLOW` allows, with no flag in its own command line. Flags are not handed down: a parent run with `--allow @lute/system` starts children that are refused `@lute/system`. Set `NEOC_ALLOW` for a process tree you trust, such as a CI job or a Lute project's own tests, and use `--allow` when only the one run should have the module.

[Feature: grant modules with flags and the environment](../../../crates/neoc/features/003-grant-modules-with-flags.feature) · [Story 003](../../../crates/neoc/requirements/stories/003-grant-modules-with-flags.md)
