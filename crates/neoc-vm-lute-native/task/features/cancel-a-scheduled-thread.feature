Feature: Cancel a thread that has not run yet
  As a script author
  I want `coroutine.close` to cancel a thread I deferred, delayed or left waiting
  So that it never runs, and the run does not wait for it

  Reference: Lute v1.0.0 has no `task.cancel`: the way to cancel a thread is `coroutine.close`, and the run loop steps
  over a queued thread that is already dead (`lute/runtime/src/runtime.cpp`, `Runtime::step`). A closed thread never runs
  again, whether it was queued by `defer`, set to run by `delay` or left waiting by `wait`, and `task.resume` of it is
  refused as of any dead thread. Each expected output is what the pinned macOS Lute prints for the same script
  (`scripts/lute.sh run main.luau`). The script asks for `@lute/task`.

  Scenario: A closed thread never runs
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local delayed = coroutine.create(function()
      	print("never delayed")
      end)
      task.delay(0.02, delayed)
      coroutine.close(delayed)
      print(coroutine.status(delayed))
      local deferred = task.defer(function()
      	print("never deferred")
      end)
      coroutine.close(deferred)
      print(coroutine.status(deferred))
      local waiting = task.spawn(function()
      	task.wait(0.02)
      	print("never waited")
      end)
      print(coroutine.status(waiting))
      coroutine.close(waiting)
      print(coroutine.status(waiting))
      print(pcall(task.resume, waiting))
      task.wait(0.1)
      print("the run goes on")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      dead
      dead
      suspended
      dead
      false	cannot resume thread with status dead
      the run goes on
      """

  Scenario: The threads left behind do not stop the others
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local closed = task.defer(function()
      	print("never")
      end)
      task.defer(function()
      	print("the next one runs")
      end)
      coroutine.close(closed)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `the next one runs`

  @lute-bug
  Scenario: The run does not wait for the timer of a closed thread
    Lute keeps its libuv timer after the thread is closed, so a run that closed a thread delayed by 30 seconds lasts
    the 30 seconds; neoc lets the timer go. See `.issues/lute/the-timer-of-a-closed-thread-keeps-the-run-alive.md`. The
    scenario is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local delayed = coroutine.create(function()
      	print("never")
      end)
      task.delay(30, delayed)
      coroutine.close(delayed)
      local waiting = task.spawn(function()
      	task.wait(30)
      	print("never")
      end)
      coroutine.close(waiting)
      print("closed both")
      """
    When I start neoc run --allow @lute/task main.luau
    Then it ends within 10 seconds
    And it exits with status 0
    And stdout is `closed both`
