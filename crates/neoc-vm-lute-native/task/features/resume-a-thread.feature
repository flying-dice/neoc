Feature: Resume a suspended thread
  As a script author
  I want `task.resume` to continue a thread that stopped
  So that I can drive a coroutine by hand and read what it does until it stops again

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lute_resume`, `LuaThread::resume`): the thread is
  resumed inside the call with the arguments and the call returns it. Only a suspended thread can be resumed: a dead
  or running one is refused, and so is anything that is not a thread. A thread that fails is reported and the caller
  goes on. Each expected output is what the pinned macOS Lute prints for the same script
  (`scripts/lute.sh run main.luau`). The script asks for `@lute/task`.

  Scenario: A thread is resumed with the arguments, and returned
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function(...)
      	print("first", ...)
      	print("second", coroutine.yield())
      end)
      local returned = task.resume(co, "a", "b")
      print(returned == co, coroutine.status(co))
      task.resume(co, "c")
      print(coroutine.status(co))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      first	a	b
      true	suspended
      second	c
      dead
      """

  Scenario: A thread that has ended, or is running, is refused
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function()
      	coroutine.yield()
      end)
      task.resume(co)
      task.resume(co)
      print(coroutine.status(co))
      print(pcall(task.resume, co))
      print(pcall(task.resume, coroutine.running()))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      dead
      false	cannot resume thread with status dead
      false	cannot resume thread with status running
      """

  Scenario: A thread that is waiting on the one that resumes it is refused
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local outer
      local inner = coroutine.create(function()
      	print(pcall(task.resume, outer :: thread))
      end)
      outer = coroutine.create(function()
      	coroutine.resume(inner)
      	print("the outer thread goes on")
      end)
      coroutine.resume(outer)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	cannot resume thread with status normal
      the outer thread goes on
      """

  @lute-bug
  Scenario: A thread that fails is reported and the caller goes on
    Lute exits 0 here (it exits 1 for a failed thread only when nothing else is left to run); neoc exits 1 for every
    thread that fails and is not caught (story 024). See
    `.issues/lute/a-thread-that-fails-sets-the-exit-status-only-when-it-ends-the-run.md`. Not compared with Lute.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function()
      	error("the thread failed")
      end)
      task.resume(co)
      print("the caller goes on", coroutine.status(co))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stdout is `the caller goes on	dead`
    And stderr says `main.luau:3: the thread failed`
