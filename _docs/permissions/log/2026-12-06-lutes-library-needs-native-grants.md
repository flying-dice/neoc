# 2026-12-06 · Lute's library asks for native grants, and @lute/process includes exit

neoc now builds Lute's native modules `@lute/process` and `@lute/system` (more follow). Each is granted by its `@lute/` name, as a built-in module is: `--allow @lute/system`, or `"allow": ["@lute/system"]` in `neoc.json`. Lute's pure-Luau `@std/*` and `@batteries/*` modules need no grant themselves, but they load the native modules they use, and those need one.

It holds for `neoc run` at Lute v1.0.0. `@std/path` loads `@std/system/platform`, which needs `@lute/system`, and its POSIX and Windows halves load `@lute/process`. A script that only joins or splits paths therefore needs both grants:

```sh
neoc run --no-prompt --allow @lute/system,@lute/process \
  -e 'local path = require("@std/path"); print(path.format(path.join("a", "b")))'
# a/b
```

With `--allow @lute/system` alone, the run fails with `permission denied for module "@lute/process"`. The consequence is that granting `@lute/process` gives the script, and every module it loads, the right to end the program with `process.exit`, and to read the working directory with `process.cwd`. (Superseded the same day: `@lute/process` now also runs programs and reads and writes the environment, so the grant is effectively full trust. See [the @lute/process grant is full trust](2026-12-06-lute-process-grant-is-full-trust.md).) `@lute/system` reveals the host name, memory figures, uptime and the temporary folder. Grant them to code you trust, or keep path handling out of untrusted code.

An embedder that offers only a list of modules (`PackageConfig::allowing`) offers a `@lute/*` module only when the list names it. NeoCloud's app grants never name one, so an app cannot load them. [Lute's path module](../../../crates/neoc-vm-lute/lute/lute/std/libs/path/posix/init.luau) · [Sandbox check](../../../crates/neocloud/crates/sandbox/tests/lute_modules.rs) · [Story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)
