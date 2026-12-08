Feature: Compile source to bytecode
  As a script author
  I want to compile Luau source into a compile result
  So that I can check that code compiles, and run it later in an environment of my own

  Reference: Lute v1.0.0 `luau.compile` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is
  what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS). Compiling never fails on
  source that does not parse: the failure comes when the result is loaded (`run-compiled-code.feature`).

  # untyped: it reads a field the result does not have, to see it is nil
  @untyped
  Scenario: compile gives a compile result that holds the bytecode string
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return x + 1")
      print(typeof(compiled), type(compiled.bytecode), #compiled.bytecode > 0, (compiled :: any).anything)
      print(pcall(function() compiled.bytecode = "x" end))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `CompileResult	string	true	nil`
    And stdout contains `attempt to index CompileResult with 'bytecode'`

  Scenario: Each option changes the bytecode on its own
    The levels are the numbers in an option table's three fields `optimizationlevel`, `debuglevel` and
    `coveragelevel`. A field the table leaves out is 1, and with no table the compiler's own defaults hold (coverage
    off). Each scenario line changes one field from the same baseline, so a field that stopped being read would show.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local source = "local function f(a) local b = a * 2 return b end\nreturn f(21)"
      local base = { optimizationlevel = 1, debuglevel = 1, coveragelevel = 0 }
      local baseline = luau.compile(source, base).bytecode
      local function same(field, level)
        local options = { optimizationlevel = 1, debuglevel = 1, coveragelevel = 0 }
        options[field] = level
        return luau.compile(source, options).bytecode == baseline
      end
      print(luau.compile(source).bytecode == baseline, luau.compile(source, {}).bytecode == baseline)
      print(same("optimizationlevel", 1), same("optimizationlevel", 0), same("optimizationlevel", 2))
      print(same("debuglevel", 1), same("debuglevel", 0), same("debuglevel", 2))
      print(same("coveragelevel", 0), same("coveragelevel", 1), same("coveragelevel", 2))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	false
      true	false	false
      true	false	false
      true	false	false
      """

  Scenario: The optimisation level changes the bytecode and not what the chunk returns
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local source = "local function f(a) local b = a * 2 return b end\nreturn f(21)"
      for _, level in { 0, 1, 2 } do
        print(level, luau.load(luau.compile(source, { optimizationlevel = level }), "=f")())
      end
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      0	42
      1	42
      2	42
      """

  Scenario: The debug level decides what a chunk can say about its own functions
    At level 0 a function has no name for `debug.info`, and a traceback line names no line number; at level 1 it has both.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local source = "local function f() return debug.info(1, 'n') end\nreturn f() .. '|' .. debug.traceback('t', 1):match('%c(c[^%c]*)')"
      for _, level in { 0, 1 } do
        local chunk = luau.load(luau.compile(source, { debuglevel = level }), "=c", { debug = debug })
        print(level, chunk())
      end
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      0	|c
      1	f|c:2
      """

  Scenario: Source that does not parse still compiles, and fails when it is loaded
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("x = = 1")
      print(typeof(compiled), #compiled.bytecode > 0)
      print(pcall(luau.load :: (luau.Bytecode, string) -> unknown, compiled, "=bad"))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      CompileResult	true
      false	bad:1: Expected identifier when parsing expression, got '='
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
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
