Feature: Read standard input
  As a script author
  I want to read what was piped to my script
  So that a script can take its input from another program or a file

  Reference: Lute v1.0.0 `lute/io/src/io.cpp` `read`: one read of standard input gives what the system returns for one
  read, not a line: a line at a terminal, with its `\n`, and up to 64 KiB of a pipe or a file. At the end of the input
  the read raises `end of file`. Each expected output is what the pinned macOS Lute prints for the same script.

  Scenario: A read gives what was piped in, newlines kept, and the next read finds the end
    Given standard input holds:
      """
      line one
      line two
      """
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local text = io.read()
      print(#text, (text:gsub("\n", "|")))
      print(pcall(io.read))
      print(pcall(function() return io.read() end))
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is:
      """
      18	line one|line two|
      false	end of file
      false	end of file
      """

  @unix
  Scenario: A long input arrives in several reads that add up to all of it
    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local total, reads = 0, 0
      while true do
      	local ok, chunk = pcall(io.read)
      	if not ok then
      		print(chunk)
      		break
      	end
      	total += #chunk
      	reads += 1
      end
      print(total, reads > 1)
      """
    And a file `long.sh` containing:
      """
      head -c 200000 /dev/zero | tr '\0' x | ./bin/neoc run --allow @lute/io main.luau
      """
    When I run /bin/sh long.sh
    Then it exits with status 0
    And stdout is:
      """
      end of file
      200000	true
      """

  @neoc-only
  Scenario: Two tasks that read take the input in the order they asked
    Lute has no counterpart: with two reads waiting on the same stream, the second `uv_read_start` replaces the first
    handle's callbacks and the script waits for ever (checked with the pinned macOS Lute). neoc gives each chunk to
    the oldest read still waiting. Each task prints its own result, and the run ends when both tasks have.

    Given standard input holds:
      """
      only
      """
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local task = require("@lute/task")
      task.spawn(function()
      	print("first", (tostring(select(2, pcall(io.read))):gsub("\n", "")))
      end)
      task.spawn(function()
      	print("second", (tostring(select(2, pcall(io.read)))))
      end)
      """
    When I run neoc run --allow @lute/io --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      first	only
      second	end of file
      """

  @lute-bug
  Scenario: A read closed in the step it was made in is not served, and the next read gets the chunk
    Lute's script waits for ever on the same input, though the pipe holds a line and then ends (checked with the
    pinned macOS Lute: `.issues/lute/a-closed-reader-takes-the-chunk-and-the-next-read-never-returns.md`). neoc suspends every read until the scheduler's next turn, even with data
    already read, so a reader closed in the same step has taken nothing, and the next read gets the chunk (NEOC-742).

    Given standard input holds:
      """
      hello
      """
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local task = require("@lute/task")
      local reader = task.spawn(function()
      	io.read()
      	print("never")
      end)
      coroutine.close(reader)
      print("next read", (io.read():gsub("\n", "|")))
      """
    When I run neoc run --allow @lute/io --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `next read	hello|`

  @unix @neoc-only
  Scenario: A read given up leaves the line, and what was read for it goes to the next read
    Lute has no counterpart: with several reads waiting on the same stream, Lute's script waits for ever (see the
    scenario above). neoc keeps one line of reads: a read whose coroutine is closed leaves it, however many there are,
    and the input read meanwhile waits for the next read to come. The script creates `ready` once it has closed the
    readers; the producer, which gives up after ten seconds, then sends its line and creates `sent`, which the script waits for before it reads.

    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      local function reader()
      	return task.spawn(function()
      		io.read()
      	end)
      end
      local first = reader()
      local many = {}
      for i = 1, 100 do
      	many[i] = reader()
      end
      for i = 100, 1, -1 do
      	coroutine.close(many[i])
      end
      coroutine.close(first)
      fs.close(fs.open("ready", "w"))
      for _ = 1, 200 do
      	if fs.exists("sent") then
      		break
      	end
      	task.wait(0.05)
      end
      assert(fs.exists("sent"), "the producer never sent its line")
      print("late", (io.read():gsub("\n", "|")))
      """
    And a file `late.sh` containing:
      """
      (for i in $(seq 1 200); do [ -f ready ] && break; sleep 0.05; done; [ -f ready ] || exit 1; echo hi; : > sent) | ./bin/neoc run --allow @lute/io --allow @lute/fs --allow @lute/task main.luau
      """
    When I run /bin/sh late.sh
    Then it exits with status 0
    And stdout is `late	hi|`

  @unix @lute-bug
  Scenario: A standard input that is a folder is reported as the system words it
    Lute never returns from a read of a folder, or of a standard input that was closed
    (`.issues/lute/a-read-of-a-folder-or-a-closed-input-never-returns.md`). neoc raises libuv's text for the system's
    refusal. This scenario is neoc's, and is not compared with Lute.

    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print(pcall(io.read))
      """
    And a file `folder.sh` containing:
      """
      ./bin/neoc run --allow @lute/io main.luau < .
      """
    When I run /bin/sh folder.sh
    Then it exits with status 0
    And stdout is `false	illegal operation on a directory`
