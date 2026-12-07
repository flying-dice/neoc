Feature: Grant @lute/fs only to the scripts I trust
  As someone running a script
  I want a script to load @lute/fs only when I grant it
  So that a script touches my files only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is reading, writing, copying, linking and removing any
  file the user running neoc may.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/fs"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      print(typeof(fs.open), typeof(fs.watch))
      """
    When I run neoc run --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is `function	function`
