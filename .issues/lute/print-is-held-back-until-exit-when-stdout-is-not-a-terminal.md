# `print` is held back until exit when stdout is not a terminal

- **What:** Lute v1.0.0's `print` is Luau's own (`luaB_print`), which writes through C's `stdout` and never flushes. C holds whole blocks back when standard output is a pipe or a file, so a running script's output does not appear until it exits or a block fills, and what is held is lost if the process is killed.
- **See it:** with `main.luau` as `print("early"); require("@lute/task").wait(3); print("late")`, `scripts/lute.sh run main.luau > out.txt` leaves `out.txt` empty until the script ends.
- **neoc:** sets C's `stdout` to go out line by line before anything runs (`crates/neoc/src/stdout.rs`). [Story 024](../../crates/neoc/requirements/stories/024-rely-on-exit-status.md) says what `print` promises, and its feature holds it.
- **Found:** running an HTTP service written in Luau on neoc 0.3.0, 2026-12-22.
