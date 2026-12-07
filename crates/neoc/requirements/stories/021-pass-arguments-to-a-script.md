---
type: story
importance: "Should have"
---

# Pass arguments to a script

As a product engineer or home-lab user, I want to hand a script command-line arguments, so that one script serves many uses, whether I run it from a path, a package or a compiled executable.

## Acceptance criteria

- `neoc run script.lua a b` gives the script a global table `_NEOC_ARGS` holding `"a"` and `"b"`, counted from 1.
- With no arguments the global `_NEOC_ARGS` is absent (nil), not an empty table.
- A package (`neoc run app.zip a b`) and `neoc run -e '<source>' a b` receive arguments the same way.
- A compiled executable takes every argument after its own name as the script's arguments, with no `--`, and does not interpret them as neoc flags (`./app --allow x` passes `--allow` and `x` to the script).
- Every argument after the script is the script's, as `lute run` hands them over: neoc reads its own flags only before the script, so `--allow`, `-A`, `--no-prompt`, `-h`, `--help`, `-e`, further paths and `--` after it reach the script as they were written (`neoc run main.luau -- --allow x` gives `--`, `--allow`, `x`) ([decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md)).
- Passing arguments to a script responds within 1.5x of the pinned OpenResty reference for the same program; above 1.1x it warns. ([decision](../decisions/024-grade-performance-against-the-openresty-reference.md))
- `@lute/process.args` is what is run, as it was given, then the script's arguments, as Lute's is (`lute run s.luau a b` gives `{"s.luau", "a", "b"}`): `neoc run s.luau a b` and `neoc s.luau a b` give `{"s.luau", "a", "b"}`, a package its path as given, `-e` the name `<eval>`, a compiled executable its own name as it was invoked. `_NEOC_ARGS` is unchanged.
- The main chunk's `...` is the same invocation, as Lute's is: what is run, as given, then the arguments (`neoc run s.luau a b` gives `s.luau`, `a`, `b`; `-e` gives `<eval>` first). The script sees no frame of neoc's below its main chunk: `error(msg, 2)` there raises the bare message, and `debug.traceback()` and `debug.info(2, ...)` see nothing below it.

**Status today:** met 1, 2, 3, 4, 5, 7, 8 (5 and 8 by [the feature](../../features/021-pass-arguments-to-a-script.feature) and feature 030's comparisons with Lute; 7 by [the feature](../../features/021-pass-arguments-to-a-script.feature), except for a compiled executable, which `neoc-vm-lute-process`'s tests and the host's code cover); 6 is measured by the paired `cli-args` reference lane as the neoc/OpenResty ratio through `ratio_gate` (fail above 1.5x, warn above 1.1x; see the [decision](../decisions/024-grade-performance-against-the-openresty-reference.md)), which moves into the features with the module kit's builtin mode.

*Inferred from the code and its tests (`_NEOC_ARGS`, the compiled-executable test); criteria 5 and 8 follow Lute since [decision 037](../decisions/037-arguments-after-the-script-are-the-scripts.md).*

## Notes

The name is `_NEOC_ARGS`, not Lua's `arg`. Whether to add `arg` is not decided.

## Related

- Story: [Compile an app to one executable](015-compile-an-app-to-one-executable.md)
