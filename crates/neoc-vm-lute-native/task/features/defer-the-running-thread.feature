Feature: Give the other threads a turn and go on
  As a script author
  I want `task.deferSelf` to put the running thread at the back of the queue and yield it
  So that the threads queued before it run first, and it goes on in its own turn

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_deferSelf`): the running thread is queued as `defer`
  queues one and then yielded; it takes no argument (`task.deferSelf does not take any arguments`, even a `nil`). Each
  expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`). The
  script asks for `@lute/task`.

  Scenario: The threads queued before it run first
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.defer(function()
      	print("the other thread")
      end)
      print("before")
      task.deferSelf()
      print("after")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      before
      the other thread
      after
      """

  Scenario: A spawned thread that defers itself yields to its caller and goes on in its turn
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.spawn(function()
      	print("one")
      	task.deferSelf()
      	print("two")
      end)
      print("the caller goes on", coroutine.status(thread))
      task.defer(function()
      	print("deferred later")
      end)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      one
      the caller goes on	suspended
      two
      deferred later
      """

  Scenario: An argument is refused
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      print(pcall(task.deferSelf, 1))
      print(pcall(task.deferSelf, nil))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	task.deferSelf does not take any arguments
      false	task.deferSelf does not take any arguments
      """
