# A closed `io.read` takes the chunk, and the next read never returns

- **What:** in Lute v1.0.0 (`lute/io/src/io.cpp`), a read whose coroutine is closed (`coroutine.close`) is still the owner of the read request on the stream. The chunk libuv delivers for it goes to the closed thread and is dropped, and the next `io.read` waits for ever, even when the pipe holds a single line and then ends. The process has to be killed.
- **See it:** with the pinned native binary (macOS), `printf 'hello\n' | scripts/lute.sh run main.luau` with:

  ```luau
  local io = require("@lute/io")
  local task = require("@lute/task")
  local reader = task.spawn(function() io.read() print("never") end)
  coroutine.close(reader)
  print("next read", (io.read():gsub("\n", "|")))
  ```

  prints nothing and does not end (killed after a minute).
- **neoc:** the first read waits for a turn of the scheduler even when its chunk is already read, so a reader closed in the same step has taken nothing, and a chunk read for a read given up goes to the next read: `next read	hello|`. Settled by [story 024](../../crates/neoc/requirements/stories/024-rely-on-exit-status.md); the feature "Read standard input" holds it (tagged `@lute-bug`).
- **Found:** NEOC-742 (a flaky CLI test), 2026-12-08.
