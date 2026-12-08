Feature: Find the module's one function and leave the table as it is
  As a script author
  I want the module's table to hold what Lute's does and to stay as it is
  So that a script that works with Lute finds the same thing

  Reference: Lute v1.0.0 `@lute/vm` (`lute/vm/src/vm.cpp`: a table with `create`, made read-only; `lute/vm/src/spawn.cpp`
  for `create`). Each expected output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute
  (`scripts/lute.sh run main.luau`): the module has no answer of its own to a platform, so no scenario needs a container.

  Scenario: The table holds create alone
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local names = {}
      for name, value in vm :: { [string]: unknown } do
      	table.insert(names, name .. ":" .. typeof(value))
      end
      table.sort(names)
      print(table.concat(names, ","))
      print(typeof(vm))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is:
      """
      create:function
      table
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The table cannot be changed
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print(pcall(function()
      	vm.extra = 1
      end))
      print(pcall(function()
      	vm.create = nil
      end))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:3: attempt to modify a readonly table
      false	./main.luau:6: attempt to modify a readonly table
      """
