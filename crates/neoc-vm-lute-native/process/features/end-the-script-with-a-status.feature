Feature: End the script with an exit status
  As a script author
  I want to end my script at once with the exit status I choose
  So that whoever ran it can tell how it went

  Reference: Lute v1.0.0 `process.exit`, which reads its status as `luaL_optinteger` does and ends the program as C's
  `exit` does, writing out what was printed. Each expected output is what Lute v1.0.0 prints for the same script.

  Scenario: exit ends the script with the status given, after what it printed
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print("leaving")
      process.exit(3)
      print("never printed")
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 3
    And stdout is `leaving`

  Scenario: exit with no status ends the script with status 0
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      ;(process.exit :: () -> ())() -- no status, which the definitions do not offer and Lute takes as 0
      print("never printed")
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is ``

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: exit refuses a status that is not a number, in Lute's words
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(pcall(process.exit, "soon"))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `false	invalid argument #1 to 'exit' (number expected, got string)`
