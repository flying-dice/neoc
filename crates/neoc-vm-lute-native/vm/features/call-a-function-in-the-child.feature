Feature: Call a function of a child VM
  As a script author
  I want to call a function of a child VM and wait for its answer
  So that work runs in the child while my script goes on with the result

  Reference: Lute v1.0.0 `@lute/vm` (`lute/vm/src/spawn.cpp`, `crossVmMarshall`). A call copies its arguments into the
  child, runs the function on a new thread of the child, and resumes the caller with what is left on the caller's
  stack: the arguments it passed, then the function's results (`add(2, 3)` answers `2 3 5`). The functions are the
  ones the module returned when `create` returned.

  Lute v1.0.0 can end a run early at a call of a child VM's function, with status 0 and the rest of its output lost
  (`.issues/lute/a-child-vm-call-can-end-the-run-early.md`), so a live run of Lute is not a reference that holds. Each
  scenario below is tagged `@lute-bug` and runs neoc alone: each expected output is what Lute v1.0.0 prints in its
  complete runs of the same script (the pinned macOS Lute, `scripts/lute.sh run main.luau`, run until it completes),
  and neoc must print all of it, every time.

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: A call answers with its arguments and then the function's results
    Given a file `child.luau` containing:
      """
      return {
      	add = function(a, b)
      		return a + b
      	end,
      	none = function() end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { add: (number, number) -> (number, number, number), none: (...number) -> ...number }
      print(child.add(2, 3))
      print(select("#", child.none(7, 8)), select("#", child.none()))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      2	3	5
      2	0
      """
    And stderr is empty

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: The child works on a copy, and the caller's own table is handed back
    Given a file `child.luau` containing:
      """
      return {
      	bump = function(t: { n: number })
      		t.n += 1
      		return "bumped", t.n
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { bump: <T>(t: T) -> (T, string, number) }
      local t = setmetatable({ n = 1 }, { __index = { kind = "mine" } })
      local same, said, inside = child.bump(t)
      print(rawequal(same, t), same.kind, t.n, said, inside)
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      true	mine	1	bumped	2
      """
    And stderr is empty

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: A child keeps its state between calls, and each child has its own
    Given a file `child.luau` containing:
      """
      local count = 0
      return {
      	bump = function()
      		count += 1
      		return count
      	end,
      }
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local first = vm.create("./child") :: { bump: () -> number }
      local second = vm.create("./child") :: { bump: () -> number }
      print(first.bump(), first.bump(), second.bump())
      print(first.bump())
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      1	2	1
      3
      """
    And stderr is empty

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: A function is the one the module returned when create returned
    Given a file `child.luau` containing:
      """
      local exports = {} :: { get: () -> string, other: (() -> string)?, swap: () -> () }
      function exports.get()
      	return "old"
      end
      function exports.other()
      	return "other"
      end
      function exports.swap()
      	exports.get = function()
      		return "new"
      	end
      	exports.other = nil
      end
      return exports
      """
    And a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { get: () -> string, other: () -> string, swap: () -> () }
      child.swap()
      print(child.get(), child.other())
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      old	other
      """
    And stderr is empty
