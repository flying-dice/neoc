# A wait that cannot yield leaves its timer running

- **What:** in Lute v1.0.0, `task.wait` starts its libuv timer before it yields (`lute/task/src/task.cpp`, `yieldLuaStateFor`, then `lua_wait`'s `lua_yield`). Where the script may not yield (a `table.sort` comparator, a metamethod), the yield fails with "attempt to yield across metamethod/C-call boundary", but the timer stays active. A script that catches the error does not end until the timer fires, and when it fires its resume lands wherever the thread waits next.
- **See it:** under `lute run`, this prints `false	attempt to yield across metamethod/C-call boundary`, then `slept	1.003`, and exits after 3 s:

  ```luau
  local task = require("@lute/task")
  print(pcall(table.sort, { 3, 1, 2 }, function(a, b)
      task.wait(1)
      return a < b
  end))
  print("slept", task.wait(3))
  ```

  The `task.wait(3)` ends after 1 s, resumed by the refused wait's timer; the loop then stays alive until the second timer fires. Without the last line the script still takes the full second to exit.
- **neoc:** the wait fails with Lute's message and lets go of its timer at once (the call is released when the yield is refused), so on neoc the script above prints `slept	3.002` (the full wait), and without its last line it ends at once (0.1 s against Lute's 2.3 s for a refused `task.wait(2)`). `@neoc/task.wait` does the same. Recorded in [story 030](../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md), PR 21.
- **Found:** reviewing local PR 21 (the scheduler's order), 2026-12-07.
