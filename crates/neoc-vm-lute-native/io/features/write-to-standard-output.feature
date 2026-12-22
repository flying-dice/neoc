Feature: Write to standard output without a newline
  As a script author
  I want to write text to standard output exactly as I give it
  So that I print prompts and partial lines that `print` cannot

  Reference: Lute v1.0.0 `lute/io/src/io.cpp` `write`: every argument is read as `luaL_checklstring` reads it (a string,
  or a number made one) and written one after another, with no separator and no newline; nothing at all is written
  when they are all empty. `io.write` writes at once, past `print`'s buffer, so in Lute a script that mixes the two
  may see them in any order: each scenario here uses one of them, and feature 024 holds neoc's order. Each expected output is what the pinned macOS
  Lute prints for the same script.

  Scenario: Strings and numbers are written one after another
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      ;(io.write :: (...string | number) -> ())("a", 1, " ", 2.5, "|", 1e300, "|", -0.0, "|", 1 / 0, "|", 0 / 0, "\n")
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
      		io.write(tostring(i), " ")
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

  @neoc-only
  Scenario: Writing to a pipe whose reader has gone is reported as the system words it
    Lute dies of `SIGPIPE` here on Unix (exit status 141, nothing said; checked with the pinned macOS Lute), as a C
    program does by default. neoc ignores `SIGPIPE`, as every Rust program does, and Windows has none, so the write
    fails and the script reads libuv's text (story 030 records the difference). The runner gives neoc a pipe whose
    read end is closed before neoc starts, so the failure does not wait on any other process.

    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      io.write("nobody is listening\n")
      """
    When neoc runs `run --allow @lute/io main.luau` with its standard output a pipe nobody reads
    Then it exits with status 1
    And stderr says `broken pipe`
