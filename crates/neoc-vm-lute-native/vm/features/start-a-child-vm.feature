Feature: Start a child VM from a module
  As a script author
  I want to start a module in a VM of its own and get the functions it exports
  So that work runs apart from my script, with no state shared

  Reference: Lute v1.0.0 `@lute/vm` (`lute/vm/src/spawn.cpp`, `VM::lua_spawn`; `definitions/vm.luau`). `vm.create(path)`
  makes a child VM, requires the module at `path` in it, and returns a table with one function for each function the
  module exported under a string key. Each expected output is what Lute v1.0.0 prints for the same script, checked with
  the pinned macOS Lute (`scripts/lute.sh run main.luau`); the module has no answer of its own to a platform, so no
  scenario needs a container. No scenario here calls a function of a child (Lute can end such a run early,
  `.issues/lute/a-child-vm-call-can-end-the-run-early.md`): those are in the features that call one.

  Scenario: The functions the module returned under a string key are offered, and nothing else
    Given a file `child.luau` containing:
      """
      return {
      	add = function(a, b)
      		return a + b
      	end,
      	nothing = function() end,
      	count = 5,
      	name = "child",
      	[1] = function() end,
      	nested = {
      		inner = function() end,
      	},
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child")
      local names = {}
      for name, value in child do
      	table.insert(names, tostring(name) .. ":" .. typeof(value))
      end
      table.sort(names)
      print(table.concat(names, " "))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is `add:function nothing:function`

  Scenario: The module runs in the child when create returns, once for each VM
    Given a file `child.luau` containing:
      """
      print("the child loads")
      return {
      	ping = function()
      		return "pong"
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      print("before")
      local first = vm.create("./child")
      local second = vm.create("./child")
      print("after", first ~= second, first.ping ~= second.ping)
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      before
      the child loads
      the child loads
      after	true	true
      """

  Scenario: The path is resolved from the script that called create, and the child requires as its module does
    Given a file `lib/child.luau` containing:
      """
      local helper = require("./helper")
      print("the child found", helper.name)
      return {}
      """
    And a file `lib/helper.luau` containing:
      """
      return { name = "the helper beside it" }
      """
    And a file `lib/maker.luau` containing:
      """
      local vm = require("@lute/vm")
      -- relative to this file, not to the script that required it
      local child = vm.create("./child")
      print("the maker started a child")
      return {}
      """
    And a file `main.luau` containing:
      """
      require("./lib/maker")
      print("done")
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      the child found	the helper beside it
      the maker started a child
      done
      """

  Scenario: A path may use backslashes, which Lute reads as slashes before it checks the prefix
    Given a file `lib/child.luau` containing:
      """
      print("the child loads")
      return {}
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      vm.create(".\\lib\\child")
      vm.create("./lib\\child")
      local ok, message = pcall(function()
      	return vm.create("lib\\child")
      end)
      print(ok, (string.gsub(tostring(message), "\n", "|")))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout contains these in order:
      """
      the child loads
      the child loads
      false	./main.luau:5: Failed to spawn, target module error: error requiring module "lib\child": require path must start with a valid prefix: ./, ../, or @|stacktrace:|
      """
