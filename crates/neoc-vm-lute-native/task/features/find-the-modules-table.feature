Feature: Find the module's six functions and leave the table as it is
  As a script author
  I want the module's table to hold what Lute's does and to stay as it is
  So that a script that works with Lute finds the same thing

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`: `Task::lib` holds `spawn`, `defer`, `resume`,
  `deferSelf`, `wait` and `delay`, and `pushLibrary` makes the table read-only). Each expected output is what Lute
  v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`): the module
  has no answer of its own to a platform, so no scenario needs a container. There is no `task.cancel`: a thread is
  cancelled with `coroutine.close` (see `cancel-a-scheduled-thread.feature`).

  Scenario: The table holds the six functions
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local names = {}
      for name, value in task :: { [string]: unknown } do
      	table.insert(names, name .. ":" .. typeof(value))
      end
      table.sort(names)
      print(table.concat(names, ","))
      print(typeof(task))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      defer:function,deferSelf:function,delay:function,resume:function,spawn:function,wait:function
      table
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The table cannot be changed
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(function()
      	task.extra = 1
      end))
      print(pcall(function()
      	task.spawn = nil
      end))
      print(pcall(setmetatable, task, {}))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:3: attempt to modify a readonly table
      false	./main.luau:6: attempt to modify a readonly table
      false	attempt to modify a readonly table
      """
