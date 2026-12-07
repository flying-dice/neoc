Feature: Compile source to bytecode
  As a script author
  I want to compile Luau source into a compile result
  So that I can check that code compiles, and run it later in an environment of my own

  Reference: Lute v1.0.0 `luau.compile` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is
  what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS). Compiling never fails on
  source that does not parse: the failure comes when the result is loaded (`run-compiled-code.feature`).

  Scenario: compile gives a compile result that holds the bytecode string
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return x + 1")
      print(typeof(compiled), type(compiled.bytecode), #compiled.bytecode > 0, compiled.anything)
      print(pcall(function() compiled.bytecode = "x" end))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `CompileResult	string	true	nil`
    And stdout contains `attempt to index CompileResult with 'bytecode'`

  Scenario: The options set the optimisation, debug and coverage levels
    The levels are the numbers in an option table's three fields `optimizationlevel`, `debuglevel` and
    `coveragelevel`. A field the table leaves out is 1, and with no table the compiler's own defaults hold (coverage
    off), so the same source compiles to different bytecode at different levels.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local source = "local function f(a) return a * 2 end\nreturn f(21)"
      local plain = luau.compile(source).bytecode
      local same = luau.compile(source, { optimizationlevel = 1, debuglevel = 1, coveragelevel = 0 }).bytecode
      local covered = luau.compile(source, {}).bytecode
      local tuned = luau.compile(source, { optimizationlevel = 2, debuglevel = 2, coveragelevel = 0 }).bytecode
      print(plain == same, plain == tuned, plain == covered, luau.load(luau.compile(source, { optimizationlevel = 2 }), "=f")())
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is `true	false	false	42`

  Scenario: Source that does not parse still compiles, and fails when it is loaded
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("x = = 1")
      print(typeof(compiled), #compiled.bytecode > 0)
      print(pcall(luau.load, compiled, "=bad"))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      CompileResult	true
      false	bad:1: Expected identifier when parsing expression, got '='
      """

  Scenario: compile is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print(pcall(luau.compile))
      print(pcall(luau.compile, {}))
      print(pcall(luau.compile, "return 1", { optimizationlevel = "high" }))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	missing argument #1 to 'compile' (string expected)
      false	invalid argument #1 to 'compile' (string expected, got table)
      false	Expected number for field "optimizationlevel"
      """
