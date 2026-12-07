# 2026-12-07 · A script runs as `lute run` runs it; NeoCloud keeps full frames

`neoc run` now reads its command line, starts the main chunk and reports an uncaught error as Lute v1.0.0's `lute run` does ([decision 037](../../../crates/neoc/requirements/decisions/037-arguments-after-the-script-are-the-scripts.md), [story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md) step 13). This holds for a script, a package and `--eval`:

- **neoc's flags go before the script; every argument after it is the script's**, flags and `--` included. `neoc run main.luau --allow std:fs` hands the script `--allow` and `std:fs` and grants nothing: write `neoc run --allow std:fs main.luau`. `neoc run main.luau -- a b` hands the script `--`, `a` and `b`; write `neoc run main.luau a b`. `run` takes one script, so a second path is an argument and a pattern is not expanded; run several scripts with a shell loop.

  ```sh
  echo 'print(select("#", ...), ...)' > args.luau
  neoc run args.luau --allow x -- -h
  # 5   args.luau   --allow   x   --   -h
  ```

- **The main chunk's `...` is what was run, then its arguments**, and no frame of neoc's sits below it: `error(msg, 2)` from the main chunk raises the bare message, and `debug.traceback()` and `debug.info(2, ...)` see nothing below it.
- **An uncaught error reads as Lute's**: the message, `stacktrace:`, then one line per frame (`[C] function error`, `./main.luau:2`), and the script is named `./main.luau`. `neoc run` compiles with Lute's settings (optimisation 2), so a local function called once is inlined and does not appear as a frame of its own, as under Lute.
- **A failed `assert` carries the caller's position** when its message is a string or a number (`./main.luau:1: assertion msg`), as Luau's does; a table message is raised as it is, so a typed error still reaches `pcall` whole.
- **A module that raises a table hands that table to `pcall(require, ...)`**, so a typed error (`{ kind = "not_found" }`) can be read there, where Lute v1.0.0 replaces any non-string module error with `unknown error while running module` and loses the value ([issue](../../../.issues/lute/a-non-string-module-error-loses-its-value.md)). A string or number error gets the module's frames after it, as in Lute; a boolean, nil, function or userdata keeps Lute's wording. Uncaught at the top level, the table's `tostring` is printed where Lute prints an empty message.
- **A refused module keeps neoc's diagnostic** (`neoc::E0004`, the call site and `--allow <module>`), also when the module that asked for it is one of Lute's library's (`@std/path` needs `@lute/system`).

NeoCloud apps are not run by Lute, so they keep the compiler settings they had (optimisation 1, debug level 1): an app's error log names every local function on the way to the failing line (`main.luau:2: in function 'check'`, then the function that called it), and NeoCloud's performance baseline does not move.

Evidence: [feature 021](../../../crates/neoc/features/021-pass-arguments-to-a-script.feature) and [feature 022](../../../crates/neoc/features/022-run-many-scripts-and-globs.feature) for the arguments; [feature 030](../../../crates/neoc/features/030-run-my-lute-project-unchanged.feature), whose scenarios compare stdout, stderr and the exit status with Lute's own image (`ghcr.io/luau-lang/lute:1.0.0`), for the frames, the report and `assert`; [feature 008](../../../crates/neoc/features/008-require-my-own-luau-files.feature) for the typed error through `require`; [feature 003](../../../crates/neoc/features/003-grant-modules-with-flags.feature) for the refusal; and the sandbox test `an_apps_error_keeps_the_frame_of_every_local_function` in `crates/neocloud/crates/sandbox/src/vm.rs` for NeoCloud.
