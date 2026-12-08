Feature: Rely on the system table being read-only
  As a script author
  I want the facts about my machine to be the ones the system reports
  So that no part of my program can change them for the rest of it

  Reference: Lute v1.0.0 `luteopen_system` (`lute/system/src/system.cpp`), which makes the table read-only with
  `lua_setreadonly`. Each expected output is what Lute v1.0.0 prints for the same script, checked with
  `scripts/lute.sh run` on macOS.

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: A value cannot be replaced, added or removed, and is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local system = require("@lute/system")
      print(pcall(function() system.os = "elsewhere" end))
      print(pcall(function() system.tmpdir = nil end))
      print(pcall(function() system.extra = 1 end))
      print(pcall(rawset, system, "os", "elsewhere"))
      print(system.os == "elsewhere", system.extra)
      """
    When I run neoc run --allow @lute/system main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:2: attempt to modify a readonly table
      false	./main.luau:3: attempt to modify a readonly table
      false	./main.luau:4: attempt to modify a readonly table
      false	attempt to modify a readonly table
      false	nil
      """
