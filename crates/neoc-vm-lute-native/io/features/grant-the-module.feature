Feature: Grant @lute/io only to the scripts I trust
  As someone running a script
  I want a script to load @lute/io only when I grant it
  So that a script reads my input and writes to my output only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is writing to standard output and reading standard input.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/io"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print(typeof(io.write), typeof(io.read))
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is `function	function`
