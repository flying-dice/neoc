# 2026-12-06 · The @lute/process grant is full trust, and @std/path needs it

`@lute/process` now offers all of Lute's process API: `run` and `system` start any program, and `env` reads and writes the environment that the programs it starts receive. The same `@lute/process` grant covers them, as it covers `exit` and `cwd`. neoc keeps one grant per module, and a grant trusts everything the module can do ([decision 031](../../../crates/neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)). This supersedes [Lute's library needs native grants](2026-12-06-lutes-library-needs-native-grants.md), which described the grant as `exit` and `cwd` only.

It holds for `neoc run` at Lute v1.0.0, whether the grant comes from `--allow`, `neoc.json`, the trust store or `NEOC_ALLOW`. `@std/path` still loads `@lute/process`, so a script that only joins paths needs the grant, and with it can start a `neoc` that is allowed everything:

```sh
printf 'print(require("std:fs") ~= nil)\n' > any.luau
neoc run --no-prompt --allow @lute/system,@lute/process -e '
  local path = require("@std/path")
  local process = require("@lute/process")
  print(path.format(path.join("a", "b")))
  print(process.run({ process.execPath(), "run", "-A", "any.luau" }).stdout)'
# a/b
# true
```

The consequence is that `@lute/process`, and so `@std/path`, is effectively `-A`, the same trust as `std:process`. `NEOC_ALLOW=@lute/process` grants it to the whole process tree. A project that granted `@lute/process` for path handling before this change gets no new prompt, so review the `allow` lists in its `neoc.json` files and the trust store, and grant it only to code you would run with `-A`.

[Permissions guide](../neoc.md) · [Story 003](../../../crates/neoc/requirements/stories/003-grant-modules-with-flags.md) · [Story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
