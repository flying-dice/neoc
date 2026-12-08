Feature: Be refused in Lute's words
  As a script author
  I want a call with the wrong arguments to fail with the message Lute gives
  So that a script that catches or prints the error reads the same under neoc

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`): every refusal is a `luaL_error`, a plain string after
  the calling line, and the module's own errors have no position when `pcall` is given the function itself. One scenario
  for each entry point, with one example of each class of refusal. Each expected output is what the pinned macOS Lute
  prints for the same script (`scripts/lute.sh run main.luau`). The script asks for `@lute/task`.

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: spawn and defer want a thread or a function, and resume wants a thread
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(task.spawn))
      print(pcall(task.spawn, 1))
      print(pcall(task.defer, "text"))
      print(pcall(task.resume))
      print(pcall(task.resume, function() end))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	task.spawn: Expected a thread or function as the first argument.
      false	task.spawn: Expected a thread or function as the first argument.
      false	task.defer: Expected a thread or function as the first argument.
      false	Expected a thread as the first argument.
      false	Expected a thread as the first argument.
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: delay wants a time and then a thread or a function
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(task.delay, "x", function() end))
      print(pcall(task.delay, nil, function() end))
      print(pcall(task.delay))
      print(pcall(task.delay, 0.1))
      print(pcall(task.delay, 0.1, 5))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	invalid type string passed into task.delay
      false	invalid type nil passed into task.delay
      false	invalid type no value passed into task.delay
      false	can only pass threads or functions to task.spawn
      false	can only pass threads or functions to task.spawn
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A refusal in the script's own call carries the calling line
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(function()
      	task.spawn(5)
      end))
      print(pcall(function()
      	task.deferSelf(1)
      end))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	./main.luau:3: task.spawn: Expected a thread or function as the first argument.
      false	./main.luau:6: task.deferSelf does not take any arguments
      """
