Feature: Run threads in the order Lute runs them
  As a script author
  I want deferred, spawned, delayed and waiting threads to take their turns in Lute's order
  So that a script that depends on that order (and Lute's order is the same on every run) prints the same under neoc

  Reference: Lute v1.0.0 (`lute/task/src/task.cpp`; the run loop in `lute/runtime/src/runtime.cpp`). `defer` and
  `deferSelf` queue a thread at the back of the queue of running threads; each turn of the loop resumes the thread at
  the front; a `wait` or a `delay` starts a libuv timer, and the timer's resume goes to the back of the queue when it
  fires; timers with the same deadline fire in the order they were set. So a `wait()` of no time always ends behind
  every thread queued before it, and `task.delay(0, ...)` set before a `wait()` runs before the wait returns. None of
  the scenarios here sleeps to order two threads: each turn is a `wait()` of no time or a `deferSelf`. Each expected
  output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`). The script asks
  for `@lute/task`.

  Scenario: Spawned and deferred threads interleave at their waits, one turn each
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.defer(function()
      	print("a1")
      	task.wait()
      	print("a2")
      	task.wait()
      	print("a3")
      end)
      task.defer(function()
      	print("b1")
      	task.wait()
      	print("b2")
      end)
      task.spawn(function()
      	print("s1")
      	task.wait()
      	print("s2")
      end)
      print("main")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      s1
      main
      a1
      b1
      s2
      a2
      b2
      a3
      """

  Scenario: A wait of no time ends behind every thread queued before it
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      for i = 1, 3 do
      	task.defer(function()
      		print("deferred", i)
      	end)
      end
      task.wait()
      print("the wait is over")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      deferred	1
      deferred	2
      deferred	3
      the wait is over
      """

  Scenario: A delay of no time set before a wait runs before the wait returns
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(0, function()
      	print("delayed")
      end)
      task.wait()
      print("waited")
      task.spawn(function()
      	task.wait()
      	print("spawned, waited")
      end)
      task.delay(0, function()
      	print("delayed after")
      end)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      delayed
      waited
      spawned, waited
      delayed after
      """

  Scenario: Threads that defer themselves take turns
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local function worker(name)
      	return function()
      		for i = 1, 2 do
      			print(name, i)
      			task.deferSelf()
      		end
      	end
      end
      task.defer(worker("a"))
      task.defer(worker("b"))
      print("main")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      main
      a	1
      b	1
      a	2
      b	2
      """

  Scenario: A coroutine the script resumes yields to the script, and the loop finishes it
    A `wait` or a `deferSelf` in a coroutine the script resumes by hand yields it, with no values, to whoever resumed
    it; the loop resumes it in its own turn.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local waiting = coroutine.create(function()
      	print("w1")
      	task.wait(0.01)
      	print("w2")
      end)
      local deferring = coroutine.create(function()
      	print("d1")
      	task.deferSelf()
      	print("d2")
      end)
      print(select("#", coroutine.resume(waiting)))
      print(select("#", coroutine.resume(deferring)))
      task.defer(function()
      	print("other")
      end)
      task.wait(0.2)
      print(coroutine.status(waiting), coroutine.status(deferring))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      w1
      1
      d1
      1
      d2
      other
      w2
      dead	dead
      """
