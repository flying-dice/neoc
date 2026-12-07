Feature: Write to standard output without a newline
  As a script author
  I want to write text to standard output exactly as I give it
  So that I print prompts and partial lines that `print` cannot

  Reference: Lute v1.0.0 `lute/io/src/io.cpp` `write`: every argument is read as `luaL_checklstring` reads it (a string,
  or a number made one) and written one after another, with no separator and no newline; nothing at all is written
  when they are all empty. `io.write` writes at once, past `print`'s buffer, so a script that mixes the two may see
  them in any order (Lute says so too): each scenario uses one of them. Each expected output is what the pinned macOS
  Lute prints for the same script.

  Scenario: Strings and numbers are written one after another
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      io.write("a", 1, " ", 2.5, "|", 1e300, "|", -0.0, "|", 1 / 0, "|", 0 / 0, "\n")
      io.write("no newline")
      io.write("<marker>\n")
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      a1 2.5|1e+300|-0|inf|nan
      no newline<marker>
      """

  Scenario: Writing nothing writes nothing
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      io.write()
      io.write("")
      io.write("", "")
      io.write("done\n")
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      done
      """

  Scenario: Writes from tasks that wait reach the output in the order of the calls
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local task = require("@lute/task")
      for i = 1, 5 do
      	task.spawn(function()
      		io.write(i, " ")
      	end)
      end
      io.write("start\n")
      """
    When I run neoc run --allow @lute/io --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      1 2 3 4 5 start
      """

  @unix @neoc-only
  Scenario: Writing to a pipe whose reader has gone is reported as the system words it
    Lute dies of `SIGPIPE` here (exit status 141, nothing said; checked with the pinned macOS Lute), as a C program
    does by default. neoc ignores `SIGPIPE`, as every Rust program does, so the write fails and the script reads
    libuv's text (story 030 records the difference). The reader closes its end of the pipe and only then creates the
    file `ready`, which the script waits for before it writes; the error goes to a file the shell shows afterwards.

    Given the environment variable `SHELL` is `/bin/sh`
    And a copy of neoc at `bin/neoc`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      while not fs.exists("ready") do
      	task.wait(0.05)
      end
      io.write("nobody is listening\n")
      """
    And a file `gone.sh` containing:
      """
      ./bin/neoc run --allow @lute/io --allow @lute/fs --allow @lute/task main.luau 2>err.txt | { exec <&-; : > ready; }
      cat err.txt
      """
    When I run /bin/sh gone.sh
    Then it exits with status 0
    And stdout contains `broken pipe`

  @windows @neoc-only
  Scenario: Writing to a pipe whose reader has gone is reported as the system words it on Windows
    As the Unix scenario above: Windows has no `SIGPIPE`, the write fails with a broken pipe or no data, and the script
    reads libuv's text. The reader creates `ready.txt` and ends, which closes its end of the pipe.

    Given a copy of neoc at `bin/neoc.exe`
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      while not fs.exists("ready.txt") do
      	task.wait(0.05)
      end
      io.write("nobody is listening\n")
      """
    And a file `gone.cmd` containing:
      """
      @echo off
      bin\neoc.exe run --allow @lute/io --allow @lute/fs --allow @lute/task main.luau 2>err.txt | cmd /c "echo ready> ready.txt"
      type err.txt
      """
    When I run C:\Windows\System32\cmd.exe /c gone.cmd
    Then it exits with status 0
    And stdout contains `broken pipe`
