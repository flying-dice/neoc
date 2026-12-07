Feature: Spawn a thread and run it at once
  As a script author
  I want `task.spawn` to start a function or a thread right now
  So that its first part runs before my script goes on, and I get the thread back to watch or resume

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_spawn`): the routine runs inside the call, up to its
  first yield, and the call returns the thread. The thread of a function is new; a thread given is resumed with the
  arguments. A routine that fails is reported (its message and stack on stderr) and the caller goes on, since the
  failure is not raised in the caller. Each expected output is what the pinned macOS Lute prints for the same script
  (`scripts/lute.sh run main.luau`). The script asks for `@lute/task`.

  Scenario: A spawned function runs before the caller goes on, with the arguments
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.spawn(function(a, b)
      	print("in the routine", a, b)
      end, "x", "y")
      print("after spawn", typeof(thread), coroutine.status(thread))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      in the routine	x	y
      after spawn	thread	dead
      """

  Scenario: A spawned function runs up to its first wait, and the caller goes on from there
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.spawn(function()
      	print("before the wait")
      	task.wait()
      	print("after the wait")
      end)
      print("the caller goes on", coroutine.status(thread))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      before the wait
      the caller goes on	suspended
      after the wait
      """

  Scenario: A thread given is resumed with the arguments and returned
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function(a, b)
      	print("the thread runs", a, b)
      end)
      local returned = task.spawn(co, "p", "q")
      print(returned == co, coroutine.status(co))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the thread runs	p	q
      true	dead
      """

  Scenario: Arguments reach the routine as they are, nil among them
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.spawn(function(...)
      	print("started with", select("#", ...), ...)
      	print("resumed with", coroutine.yield())
      end, 1, nil, 3)
      print(coroutine.status(thread))
      task.resume(thread, "again")
      print(coroutine.status(thread))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      started with	3	1	nil	3
      suspended
      resumed with	again
      dead
      """

  Scenario: A routine that fails is reported and the caller goes on
    The thread ends `dead`, and the message of the failure reaches stderr as for any thread that fails.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local thread = task.spawn(function()
      	error("the routine failed")
      end)
      print("the caller goes on", coroutine.status(thread))
      """
    When I run neoc run --allow @lute/task main.luau
    Then stdout is `the caller goes on	dead`
    And stderr says `main.luau:3: the routine failed`

  @lute-bug
  Scenario: A thread that fails fails the run
    Lute exits 0 here, and exits 1 for a failed thread only when nothing else is left to run; neoc exits 1 for every
    thread that fails and is not caught. See `.issues/lute/a-thread-that-fails-sets-the-exit-status-only-when-it-ends-the-run.md`.
    The scenario is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.spawn(function()
      	error("the routine failed")
      end)
      print("the caller goes on")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stdout is `the caller goes on`
    And stderr says `main.luau:3: the routine failed`
