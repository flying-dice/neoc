Feature: A create that cannot be done is refused in Lute's words
  As a script author
  I want `vm.create` to fail as it does under Lute when the path or the module is wrong
  So that the error I catch or read says the same thing under either runtime

  Reference: Lute v1.0.0 `@lute/vm` (`lute/vm/src/spawn.cpp`, `VM::lua_spawn`): `luaL_checkstring` on the path, then
  `luaL_error` with `Failed to spawn, target module error: <the module's error>`, `stacktrace:` and nothing (the child's
  stack is empty by then), or `Module <path> did not return a table`. Each message comes after the position of the
  line that called `create`, except when `create` is called by native code (`pcall(vm.create, path)`), which has no
  script to require from. Each expected line is what Lute v1.0.0 prints for the same script, checked with the pinned
  macOS Lute (`scripts/lute.sh run main.luau`); no scenario needs a container. In the output below a line break inside
  a message is written `\n`.

  Background: each script catches what its call raises and prints it on one line
    Given a file `raises.luau` containing:
      """
      error("boom", 0)
      return {}
      """
    And a file `notable.luau` containing:
      """
      return 1
      """
    And a file `broken.luau` containing:
      """
      local = = 1
      """
    And a file `child.luau` containing:
      """
      return { ok = function() return true end }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local function show(call)
      	local ok, message = pcall(call)
      	print(ok, (string.gsub(tostring(message), "\n", "\\n")))
      end
      show(function() return vm.create("./missing") end)
      show(function() return vm.create("./raises") end)
      show(function() return vm.create("./notable") end)
      show(function() return vm.create("./broken") end)
      show(function() return vm.create("child") end)
      show(function() return vm.create("./child.luau") end)
      show(function() return vm.create("@lute/nothere") end)
      show(function() return vm.create(12) end)
      show(function() return vm.create("") end)
      show(function() return vm.create({}) end)
      show(function() return vm.create(nil) end)
      show(function() return vm.create(newproxy()) end)
      show(function() return vm.create(function() end) end)
      show(vm.create)
      show(function() return vm.create(true) end)
      local ok, message = pcall(vm.create, "./child")
      print(ok, (string.gsub(message, "\n", "\\n")))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A module that cannot be required fails the call with the module's own error and an empty stack
    Then stdout contains these in order:
      """
      false	./main.luau:6: Failed to spawn, target module error: error requiring module "./missing": could not resolve child component "missing"\nstacktrace:\n
      false	./main.luau:7: Failed to spawn, target module error: boom[C] function error\n./raises.luau:1\n\nstacktrace:\n
      false	./main.luau:9: Failed to spawn, target module error: ./broken.luau:1: Expected identifier when parsing variable name, got '='\nstacktrace:\n
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A module that returns something other than a table is refused
    Then stdout contains these in order:
      """
      false	./main.luau:8: Module ./notable did not return a table
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A path must start with ./, ../ or @, and name a module
    Then stdout contains these in order:
      """
      false	./main.luau:10: Failed to spawn, target module error: error requiring module "child": require path must start with a valid prefix: ./, ../, or @\nstacktrace:\n
      false	./main.luau:11: Failed to spawn, target module error: error requiring module "./child.luau": could not resolve child component "child.luau"\nstacktrace:\n
      false	./main.luau:12: Failed to spawn, target module error: error requiring module "@lute/nothere": could not resolve child component "nothere"\nstacktrace:\n
      false	./main.luau:13: Failed to spawn, target module error: error requiring module "12": require path must start with a valid prefix: ./, ../, or @\nstacktrace:\n
      false	./main.luau:14: Failed to spawn, target module error: error requiring module "": require path must start with a valid prefix: ./, ../, or @\nstacktrace:\n
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: The path must be a string, or a number that spells one
    Then stdout contains these in order:
      """
      false	./main.luau:15: invalid argument #1 to 'create' (string expected, got table)
      false	./main.luau:16: invalid argument #1 to 'create' (string expected, got nil)
      false	./main.luau:17: invalid argument #1 to 'create' (string expected, got userdata)
      false	./main.luau:18: invalid argument #1 to 'create' (string expected, got function)
      false	missing argument #1 to 'create' (string expected)
      false	./main.luau:20: invalid argument #1 to 'create' (string expected, got boolean)
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: Called by native code, create has no script to require from
    Then stdout contains these in order:
      """
      false	Failed to spawn, target module error: require is not supported in this context\nstacktrace:\n
      """

  # Lute's require refuses a module that returns nothing with `module ./nothing must return a single value, if it has
  # no return value, you should explicitly return `nil``; neoc's require answers `true` for it, so the module is "not a
  # table". A module that raises a table is `unknown error while running module` followed by the module's frames in
  # Lute; neoc's require hands the table through, so the message has no frames. neoc's own words, not compared with
  # Lute; story 030 records both.
  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A module that returns nothing, or raises a table, is refused in neoc's words
    Given a file `nothing.luau` containing:
      """
      local x = 1
      """
    And a file `table.luau` containing:
      """
      error({ code = 1 })
      """
    And a file `other.luau` containing:
      """
      local vm = require("@lute/vm")
      local function show(call)
      	local ok, message = pcall(call)
      	print(ok, (string.gsub(tostring(message), "\n", "\\n")))
      end
      show(function() return vm.create("./nothing") end)
      show(function() return vm.create("./table") end)
      """
    When I run neoc run --allow @lute/vm other.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./other.luau:6: Module ./nothing did not return a table
      false	./other.luau:7: Failed to spawn, target module error: unknown error while running module\nstacktrace:\n
      """
