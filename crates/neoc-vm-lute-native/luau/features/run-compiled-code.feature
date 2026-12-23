Feature: Run compiled code in an environment of my own
  As a script author
  I want to turn a compile result into a function, named as I choose and with the globals I choose
  So that I can run generated or configured code without giving it my own environment

  Reference: Lute v1.0.0 `luau.load` (`definitions/luau.luau`, `lute/luau/src/luau.cpp`). Each expected output is
  what the pinned Lute v1.0.0 prints for the same script (`scripts/lute.sh run`, macOS), and the last scenario is
  compared with Lute's image on Linux. `load` takes only what `luau.compile` returned: bytes read from a file or a
  string cannot be run (neoc's decision 015), which is also how Lute's `load` reads its first argument.

  Scenario: load gives a function that runs with the environment it was given
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return x + 1, ...")
      local f = luau.load(compiled, "=chunk", { x = 41 })
      print(f("a", "b"))
      print(luau.load(luau.compile("return print ~= nil"), "=chunk")())
      print(luau.load(luau.compile("return print == nil"), "=chunk", {})())
      print(luau.load(luau.compile("return 1"), "=chunk", nil)())
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      42	a	b
      true
      true
      1
      """

  Scenario: The chunk name is how an error in the chunk names it
    A name that starts with `=` is used as it stands, one that starts with `@` is a file name, and any other is shown
    as `[string "..."]`, as `load` does in Luau.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      print(pcall(luau.load(luau.compile("return y.z"), "=named", {})))
      print(pcall(luau.load(luau.compile("local a = 1\nerror('boom')"), "named")))
      print(pcall(luau.load(luau.compile("local a = 1\nerror('boom')"), "@dir/file.luau")))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	named:1: attempt to index nil with 'z'
      false	[string "named"]:2: boom
      false	dir/file.luau:2: boom
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Bytes that did not come from compile are not run
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local bytes = luau.compile("return 1").bytecode
      print(pcall(luau.load, bytes, "=chunk"))
      print(pcall(luau.load, { bytecode = bytes }, "=chunk"))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	invalid argument #1 to 'load' (CompileResult expected, got string)
      false	invalid argument #1 to 'load' (CompileResult expected, got table)
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: load is refused in Lute's words
    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return 1")
      print(pcall(luau.load, compiled))
      print(pcall(luau.load))
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	missing argument #2 to 'load' (string expected)
      false	missing argument #1 to 'load' (CompileResult expected)
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @lute-bug
  @untyped
  Scenario: An environment that is not a table is refused, where Lute reads it as a table and crashes
    Lute v1.0.0 hands a number, a string or a boolean to Luau as the environment table: `load` returns a function
    and calling it ends the process (`.issues/lute/load-reads-a-non-table-environment-as-a-table.md`). neoc refuses
    each first, catchably.

    Given a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return 1")
      for _, env in { 42, "some string", true, false, function() end, compiled } do
        local ok, message = pcall(luau.load, compiled, "=chunk", env)
        print(ok, message)
      end
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout contains `false	invalid argument #3 to 'load' (table expected, got number)`
    And stdout contains `false	invalid argument #3 to 'load' (table expected, got string)`
    And stdout contains `false	invalid argument #3 to 'load' (table expected, got boolean)`
    And stdout contains `false	invalid argument #3 to 'load' (table expected, got function)`
    And stdout contains `false	invalid argument #3 to 'load' (table expected, got CompileResult)`

  # untyped: it runs Lute's own checks of refusals, deliberately wrong calls included
  @linux @needs-docker
  @untyped
  Scenario: On Linux compile and load answer as they do under Lute in its image
    Given the environment variable `NEOC_ALLOW` is `@lute/luau`
    And a file `main.luau` containing:
      """
      local luau = require("@lute/luau")
      local compiled = luau.compile("return x + 1, ...")
      print(typeof(compiled), luau.load(compiled, "=chunk", { x = 41 })("a"))
      print(pcall(luau.load(luau.compile("return y.z"), "=named", {})))
      print(pcall(luau.load, luau.compile("x = = 1"), "=bad"))
      print(pcall(luau.load, compiled))
      print(pcall(luau.compile, "return 1", { debuglevel = {} }))
      """
    When I compare the script `main.luau` under neoc and under Lute in Lute's image
    Then both exit with status 0
    And both print the same, non-empty stdout
    And both print the same stderr

  Scenario: Code loaded without an environment and the script read each other's globals as they are now
    A global's field is read again each time, though Luau could settle it once, when the code is loaded.

    Given a file `main.luau` containing:
      """
      --!nonstrict
      local luau = require("@lute/luau")
      state = { count = 1 }
      local read = luau.load(luau.compile("return function() return state.count end"), "reads")()
      print(read())
      state = { count = 2 }
      print(read())
      """
    When I run neoc run --allow @lute/luau main.luau
    Then it exits with status 0
    And stdout is:
      """
      1
      2
      """
