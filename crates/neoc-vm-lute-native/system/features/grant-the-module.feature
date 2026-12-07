Feature: Grant @lute/system only to the scripts I trust
  As someone running a script
  I want a script to load @lute/system only when I grant it
  So that a script cannot read facts about my machine unless I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/system"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(typeof(system.threadCount), typeof(system.os))
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is `function	string`
