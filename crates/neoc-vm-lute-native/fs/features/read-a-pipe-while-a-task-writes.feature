@unix
Feature: Keep the other tasks running while a file call waits
  As a script author
  I want a call that waits on the system not to stop my other tasks
  So that a script can read a named pipe in one task while another task writes it

  Reference: Lute v1.0.0 `lute/fs/src/fs.cpp`: every call but `watch` yields while libuv does its work, so the other tasks
  run meanwhile. Opening a named pipe to read waits for a writer, and reading it waits for the writer's data and its
  close; the task that writes is another of the script's. neoc runs each call's work on a thread of its own while the
  calling task waits, so this goes the same way. Each expected output is what the pinned macOS Lute prints for the same
  script. The scenario ends when the reader has read to the writer's close, and needs no wait of any length.

  Background:
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`

  Scenario: A task reads a named pipe while the script writes it
    macOS can lose the end of a FIFO's input when its only writer closes while a read is starting
    (`.issues/macos/a-fifo-read-can-miss-its-only-writers-close.md`). The script gives the reader its end again
    when it has not come a second after the writer closed: it opens the pipe to write once more, which the waiting
    reader makes possible, and closes it. The reader's handle stays open until the loop has ended, so the pipe always has a reader to
    open it against. And the shell `exec`s neoc, so a run that never ends is the deadline's to
    kill, not a shell's.

    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      local done = false
      local reader: fs.FileHandle
      task.spawn(function()
          reader = fs.open("pipe")
          print("read", fs.read(reader))
          done = true
      end)
      local writer = fs.open("pipe", "w")
      fs.write(writer, "through the pipe")
      fs.close(writer)
      for tick = 1, 400 do
          if done then
              break
          end
          task.wait(0.05)
          if tick % 20 == 0 and not done then
              fs.close(fs.open("pipe", "w"))
          end
      end
      assert(done, "the reader never read to the end")
      fs.close(reader)
      """
    And a file `run.sh` containing:
      """
      mkfifo pipe
      exec ./bin/neoc run --allow @lute/fs --allow @lute/task main.luau
      """
    When I run /bin/sh run.sh
    Then it exits with status 0
    And stdout is `read	through the pipe`
