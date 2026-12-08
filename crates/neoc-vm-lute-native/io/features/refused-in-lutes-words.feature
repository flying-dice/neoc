Feature: A wrong call is refused in Lute's words
  As a script author
  I want a call with the wrong arguments to fail as it does under Lute
  So that the error I catch or read says the same thing under either runtime

  Reference: Lute v1.0.0 `lute/io/src/io.cpp`: `write` raises `luaL_checklstring`'s `invalid argument #n to 'write'
  (string expected, got <type>)` after the position of the calling line, and counts a number as a string. `read` takes
  no arguments and ignores any it is given. Each expected line is what Lute v1.0.0 prints for the same script, checked
  with `scripts/lute.sh run` (the pinned macOS release). Each entry point has one example of each class of error it
  raises; the other types are unit tests.

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: write names the argument and the type it got
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local function try(call)
      	print(select(2, pcall(call)))
      end
      try(function() io.write("x", {}) end)
      try(function() io.write(nil) end)
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is:
      """
      ./main.luau:5: invalid argument #2 to 'write' (string expected, got table)
      ./main.luau:6: invalid argument #1 to 'write' (string expected, got nil)
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Nothing is written when an argument is refused
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print(pcall(function() io.write("never", 1, true) end))
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is `false	./main.luau:2: invalid argument #3 to 'write' (string expected, got boolean)`

  Scenario: read ignores the arguments it is given
    Given standard input holds:
      """
      text
      """
    And a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print((io.read(1, 2):gsub("\n", "|")))
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is `text|`
