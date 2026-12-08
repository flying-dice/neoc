Feature: Find the module's functions and leave them as they are
  As a script author
  I want the module's table to hold what Lute's does and to stay as it is
  So that a script that works with Lute finds the same things

  Reference: Lute v1.0.0 `@lute/io` (`definitions/io.luau`, `lute/io/src/io.cpp`, which wins where they differ). Each
  expected output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute
  (`scripts/lute.sh run main.luau`).

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The table holds write and read, and cannot be changed
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      local names = {}
      for name in io do
      	table.insert(names, name)
      end
      table.sort(names)
      print(table.concat(names, ","))
      print(pcall(function() io.extra = 1 end))
      print(pcall(function() io.write = nil end))
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is:
      """
      read,write
      false	./main.luau:8: attempt to modify a readonly table
      false	./main.luau:9: attempt to modify a readonly table
      """
