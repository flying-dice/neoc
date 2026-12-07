Feature: Defer a thread until the caller has yielded
  As a script author
  I want `task.defer` to queue a function or a thread for the next turn
  So that it runs after my script's current thread stops, in the order I queued it

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_defer`; the run loop in
  `lute/runtime/src/runtime.cpp`): the thread goes to the back of the queue of running threads and the call returns it at
  once; each turn of the loop resumes one thread from the front. Each expected output is what the pinned macOS Lute
  prints for the same script (`scripts/lute.sh run main.luau`). The script asks for `@lute/task`.

  Scenario: A deferred function runs after the caller finishes, with the arguments
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.defer(function(a, b)
      	print("in the routine", a, b)
      end, "x", "y")
      print("after defer", typeof(thread), coroutine.status(thread))
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      after defer	thread	suspended
      the caller finishes
      in the routine	x	y
      """

  Scenario: A thread given is queued with the arguments and returned
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function(a, b)
      	print("the thread runs", a, b)
      end)
      print(task.defer(co, 1, 2) == co, coroutine.status(co))
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      true	suspended
      the caller finishes
      the thread runs	1	2
      """

  Scenario: Deferred functions run in the order they were queued
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      for i = 1, 3 do
      	task.defer(function()
      		print("deferred", i)
      	end)
      end
      print("queued")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      queued
      deferred	1
      deferred	2
      deferred	3
      """

  @lute-bug
  Scenario: A deferred function that fails is reported and the next one still runs
    Lute exits 0 here (it exits 1 for a failed thread only when nothing else is left to run); neoc exits 1 for every
    thread that fails and is not caught (story 024). See
    `.issues/lute/a-thread-that-fails-sets-the-exit-status-only-when-it-ends-the-run.md`. Not compared with Lute.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.defer(function()
      	error("the deferred routine failed")
      end)
      task.defer(function()
      	print("the next one still runs")
      end)
      print("queued")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stdout is:
      """
      queued
      the next one still runs
      """
    And stderr says `main.luau:3: the deferred routine failed`
