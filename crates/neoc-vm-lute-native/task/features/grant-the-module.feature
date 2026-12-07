Feature: Grant @lute/task only to the scripts I trust
  As someone running a script
  I want a script to load @lute/task only when I grant it
  So that a script starts threads and timers only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is running code later (a thread of its own, a timer) and
  keeping the run alive until that code has finished.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/task"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(typeof(task.spawn))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `function`
