Feature: Grant @lute/time only to the scripts I trust
  As someone running a script
  I want a script to load @lute/time only when I grant it
  So that a script reads the clock only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is reading the monotonic clock.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/time"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      print(typeof(time.now), typeof(time.since), typeof(time.duration))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is `function	function	table`
