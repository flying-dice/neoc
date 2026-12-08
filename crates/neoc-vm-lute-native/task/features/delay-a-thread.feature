Feature: Delay a thread until a time has passed
  As a script author
  I want `task.delay` to run a function or a thread after a number of seconds or a duration
  So that it runs later, in the order of its deadline, and the run lasts until it has finished

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_delay`): the time is a number of seconds or a
  `Duration` from `@lute/time`, truncated to whole milliseconds; the routine runs with the arguments once the time has
  passed, and the run does not end before it has. Timers fire in the order they were set when their deadlines are the
  same. The docs say the call returns the thread; Lute's returns a function instead (see the `@lute-bug` scenario).
  Each expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run main.luau`). The
  script asks for `@lute/task`, and `@lute/time` where it uses a duration. The deadlines in these scenarios are
  hundreds of milliseconds apart, so a loaded machine does not change their order.

  Scenario: A delayed function runs after the caller finishes, with the arguments
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(0.02, function(a, b)
      	print("delayed", a, b)
      end, "p", "q")
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the caller finishes
      delayed	p	q
      """

  Scenario: A duration is as good as a number of seconds
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local task = require("@lute/task")
      task.delay(time.duration.milliseconds(20), function()
      	print("delayed")
      end)
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/time --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the caller finishes
      delayed
      """

  Scenario: A thread given is resumed with the arguments
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function(a, b)
      	print("the thread runs", a, b)
      end)
      task.delay(0.02, co, 1, 2)
      print(coroutine.status(co))
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      suspended
      the thread runs	1	2
      """

  Scenario: Every delayed thread runs, and the run lasts until the last has
    The order of deadlines, and a duration's exact length, are proved on a paused clock in the unit tests: neoc counts
    each deadline from its own `delay` call, so a script held up for longer than the gap between two deadlines would
    reorder them, and no feature can rule that out.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local ran = 0
      local function done(name: string)
      	return function()
      		ran += 1
      		if ran == 3 then
      			print("all three ran, the last was " .. name)
      		end
      	end
      end
      task.delay(0.05, done("a"))
      task.delay(0.03, done("a"))
      task.delay(0.01, done("a"))
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the caller finishes
      all three ran, the last was a
      """

  Scenario: Delays of no time run in the order they were made, after the caller finishes
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(0, function()
      	print("one")
      end)
      task.delay(0, function()
      	print("two")
      end)
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the caller finishes
      one
      two
      """

  @lute-bug
  Scenario: A negative delay is none
    Lute's conversion of a negative time to milliseconds is undefined behaviour; neoc waits no time, which is what the
    pinned macOS Lute was seen to do. See `.issues/lute/a-negative-wait-converts-with-undefined-behaviour.md`.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(-1, function()
      	print("delayed")
      end)
      print("the caller finishes")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      the caller finishes
      delayed
      """

  Scenario: A delayed thread that waits in its turn keeps the run alive
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(0.02, function()
      	print("delayed")
      	task.wait(0.02)
      	print("and finished")
      end)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      delayed
      and finished
      """

  @lute-bug
  Scenario: The call returns the thread
    Lute v1.0.0 returns a function here, never the thread its documentation promises; neoc returns the thread, as
    `spawn` and `defer` do. See `.issues/lute/task-delay-returns-a-function-not-the-thread.md`. The scenario is not
    compared with Lute.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local co = coroutine.create(function() end)
      local from_function = task.delay(0.01, function() end)
      local from_thread = task.delay(0.01, co)
      print(typeof(from_function), typeof(from_thread), from_thread == co)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `thread	thread	true`
