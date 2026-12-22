# 2026-12-22 · `print` goes out line by line

A long-running script whose output was a pipe or a file, such as a web service in a container, showed nothing until it ended: `print` writes through C's `stdout`, which holds whole blocks back unless it is a terminal. What was held was lost if the process was killed with SIGKILL. Lute v1.0.0 does the same ([issue](../../../.issues/lute/print-is-held-back-until-exit-when-stdout-is-not-a-terminal.md)).

`neoc` now sends each line out before `print` returns, whatever standard output is:

```sh
neoc run --allow @lute/task -e 'print("early"); require("@lute/task").wait(3); print("late")' | cat
# "early" appears at once, "late" after 3 seconds
```

What follows for a script:

- **The bytes are the same**; only when they arrive changes.
- **`print` and `@lute/io`'s `write` now reach a pipe or a file in the order a script calls them**, as they did at a terminal. Before, `io.write` overtook what `print` had held.
- **Each line costs one system call.** Printing 1,000,000 lines of about 55 bytes (the whole `neoc run`, median of 7 alternating runs, release build, Linux x86_64, Xeon E3-1240 v2) took 0.51 s before and 1.71 s after to a pipe, and 0.71 s before and 1.78 s after to a file: a little over 1 µs a line. A script that writes a great deal of output at once can join it (`table.concat(lines, "\n")`) and print it in one call.

NeoCloud apps are unaffected: their `print` goes to the app log.

Evidence: the `@ac-9` scenarios of [feature 024](../../../crates/neoc/features/024-rely-on-exit-status.feature).
