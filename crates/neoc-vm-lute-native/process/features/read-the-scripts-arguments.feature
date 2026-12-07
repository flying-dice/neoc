Feature: Read the script's arguments
  As a script author
  I want the arguments my script was run with
  So that one script serves many runs

  Reference: Lute v1.0.0 `process.args`: the script's path, then its arguments, read-only. Each expected output is
  what Lute v1.0.0 prints for the same script and arguments.

  Scenario: args holds the script, then the arguments given after it
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(#process.args, table.concat(process.args, "|"))
      """
    When I run neoc run --allow @lute/process main.luau -- one "two words"
    Then it exits with status 0
    And stdout is `3	main.luau|one|two words`

  Scenario: args cannot be changed
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(function() process.args[1] = "other.luau" end))
      print(process.args[1])
      """
    When I run neoc run --allow @lute/process ./main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:2: attempt to modify a readonly table
      ./main.luau
      """
