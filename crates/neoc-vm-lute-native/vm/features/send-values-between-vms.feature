Feature: Send values between a script and a child VM
  As a script author
  I want to pass values to a child's function and get values back
  So that the two VMs share data by value and nothing else

  Reference: Lute v1.0.0 `@lute/vm` (`lute/vm/src/spawn.cpp`, `copyLuauObject`). `nil`, booleans, numbers, strings and
  tables of those cross by copy, in both directions; a table is copied by value, with its keys, and without its
  metatable; anything else (a function, a buffer, a vector, a userdata, a thread) is refused with `Failed to copy
  arguments between VMs`. A call answers with the caller's own arguments and then the function's results, so a copy
  that comes back is the one after them.

  Lute v1.0.0 can end a run early at a call of a child VM's function
  (`.issues/lute/a-child-vm-call-can-end-the-run-early.md`), so each scenario below that calls one is tagged
  `@lute-bug` and runs neoc alone: each expected output is what Lute v1.0.0 prints in its complete runs of the same
  script (the pinned macOS Lute, `scripts/lute.sh run main.luau`, run until it completes), and neoc must print all of
  it, every time. Where Lute itself crashes (a table nested beyond about 22 levels, a result that cannot be copied),
  the scenario says so and holds neoc to the behaviour it keeps.

  Background:
    Given a file `child.luau` containing:
      """
      return {
      	echo = function(...)
      		return ...
      	end,
      	kind = function(t: { unknown })
      		return type(t), getmetatable(t) == nil, #t
      	end,
      	function_back = function()
      		return function() end
      	end,
      	table_back = function()
      		return { 1, { 2, function() end } }
      	end,
      }
      """

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: nil, booleans, numbers and nested tables cross in both directions by value
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { echo: (nil, boolean, number, { inner: { boolean | number }, label: string }) -> (nil, boolean, number, { inner: { boolean | number }, label: string }, nil, boolean, number, { inner: { boolean | number }, label: string }) }
      local sent = { inner = { false, 2.5 }, label = "x" }
      local answer = table.pack(child.echo(nil, true, 7, sent))
      local copy = answer[8] :: { inner: { boolean | number }, label: string }
      print(answer.n, tostring(answer[5]), tostring(answer[6]), tostring(answer[7]))
      print(rawequal(answer[4], sent), rawequal(copy, sent), copy.inner[1], copy.inner[2], copy.label)
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      8	nil	true	7
      true	false	false	2.5	x
      """
    And stderr is empty

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  @lute-bug
  Scenario: A table loses its metatable and keeps its keys, and a string keeps every byte
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { kind: <T>(T) -> (T, string, boolean, number), echo: <T>(T) -> (T, T) }
      local t = setmetatable({ 1, 2, 3 }, { __index = { kind = "mine" } })
      print(select(2, child.kind(t)))
      local _, text = child.echo("a\0b\xff")
      print(#text, text == "a\0b\xff")
      local _, mixed = child.echo({ 10, 20, x = { y = "z" }, [true] = "b", [1.5] = "f" })
      print(mixed[1], mixed[2], mixed.x.y, mixed[true], mixed[1.5])
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      table	true	3
      4	true
      10	20	z	b	f
      """
    And stderr is empty

  # .issues/lute/a-child-vm-call-can-end-the-run-early.md
  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @lute-bug
  @untyped
  Scenario: A value that cannot be copied is refused, and the call is not made
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { [string]: (...any) -> ...any }
      print(pcall(child.echo, function() end))
      print(pcall(child.echo, { fn = function() end }))
      print(pcall(child.echo, { [function() end] = 1 }))
      print(pcall(child.echo, buffer.create(1)))
      print(pcall(child.echo, vector.create(1, 2, 3)))
      print(pcall(child.echo, newproxy()))
      print(pcall(child.echo, coroutine.create(print)))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      """
    And stderr is empty

  # Lute copies a table by recursion that overruns the stack it copies into: a table nested beyond about 22 levels
  # crashes it (a bus error or a segmentation fault), and so does a table that holds itself. neoc copies a table down to
  # 200 levels and refuses a deeper one, and a cycle, with the error it gives any value it cannot copy.
  # .issues/lute/copying-a-deeply-nested-table-between-vms-crashes.md
  @lute-bug
  Scenario: A table nested far deeper than Lute can copy is copied, and one that is too deep or holds itself is refused
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { echo: <T>(T) -> (T, T) }
      type Nested = { next: Nested? }
      local function nested(depth: number): Nested
      	local top: Nested = {}
      	local at = top
      	for _ = 1, depth do
      		local inner: Nested = {}
      		at.next = inner
      		at = inner
      	end
      	return top
      end
      local function depth_of(t: Nested)
      	local depth = 0
      	while t.next do
      		depth += 1
      		t = t.next
      	end
      	return depth
      end
      local _, copy = child.echo(nested(150))
      print(depth_of(copy))
      print(pcall(child.echo, nested(250)))
      local cycle = {}
      cycle.self = cycle
      print(pcall(child.echo, cycle))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      150
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      """
    And stderr is empty

  # Lute checks a child's results the same way, but raises the refusal in the child's thread with nothing to catch it:
  # the process aborts (`terminating due to uncaught exception of type lua_exception`). neoc raises it in the caller,
  # where `pcall` gets it.
  # .issues/lute/a-child-function-that-returns-what-cannot-be-copied-aborts-lute.md
  @lute-bug
  Scenario: A child's function that returns what cannot be copied fails the call
    Given a file `main.luau` containing:
      """
      local vm = require("@lute/vm")
      local child = vm.create("./child") :: { function_back: () -> (), table_back: () -> () }
      print(pcall(child.function_back))
      print(pcall(child.table_back))
      """
    When I run neoc run --allow @lute/vm main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      false	Failed to copy arguments between VMs
      false	Failed to copy arguments between VMs
      """
    And stderr is empty
