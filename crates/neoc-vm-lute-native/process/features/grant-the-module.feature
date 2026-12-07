Feature: Grant @lute/process only to the scripts I trust
  As someone running a script
  I want a script to load @lute/process only when I grant it
  So that a script cannot run programs or read my environment unless I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/process"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local process = require("@lute/process")
      print(typeof(process.run), typeof(process.env))
      """
    When I run neoc run --allow @lute/process main.luau
    Then it exits with status 0
    And stdout is `function	table`
