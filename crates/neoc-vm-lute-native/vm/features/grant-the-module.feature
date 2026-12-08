Feature: Grant @lute/vm only to the scripts I trust
  As someone running a script
  I want a script to load @lute/vm only when I grant it
  So that a script starts child VMs only when I allow it

  Reference: neoc's grants (story 003, decision 031). Lute has no permission model; the grant is neoc's, and it trusts
  the script with everything the module can do, which here is running other modules in VMs of their own, each with the
  grants of the script that started it and never more.

  Scenario: Without a grant the script cannot load the module
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print("loaded")
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stdout does not contain `loaded`
    And stderr says `permission denied for module "@lute/vm"`

  Scenario: A grant on the command line lets the script load it
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print(typeof(vm.create))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is `function`

  @neoc-only
  Scenario: A child VM is refused a module its parent was not granted
    Lute has no grants, so this scenario is neoc's own and is not compared with Lute.

    Given a file `child.luau` containing:
      """
      local ok, err = pcall(require, "@lute/task")
      return { granted = function() return ok, if ok then "" else tostring(err) end }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { granted: () -> (boolean, string) }
      print(child.granted())
      """
    When I run neoc run --no-prompt --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout contains `permission denied for module "@lute/task"`

  @neoc-only
  Scenario: A child VM gets a module its parent was granted
    Given a file `child.luau` containing:
      """
      local ok, err = pcall(require, "@lute/task")
      return { granted = function() return ok, if ok then "" else tostring(err) end }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { granted: () -> (boolean, string) }
      print(child.granted())
      """
    When I run neoc run --allow @lute/vm --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `true`
