Feature: Wait for a duration
  As a script author
  I want `task.wait` to take a duration, and to be told plainly when I hand it something else
  So that a span made with `@lute/time` works as the time to wait, and a mistake is easy to read

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_wait`): `wait` takes nothing, `nil`, a number of
  seconds, or a `Duration` (`luaL_checkudata` of the `duration` type). `time.now()` is an `Instant`, which Lute refuses:
  `task.wait(time.now())` is an error in Lute too, not a wait. Any other type (a string, a boolean) falls through
  Lute's switch and waits no time. The time is truncated to whole milliseconds and the call returns the seconds
  waited. Each expected output is what the pinned macOS Lute prints for the same script (`scripts/lute.sh run
  main.luau`). The script asks for `@lute/time` and `@lute/task`.

  Scenario: task.wait waits for a duration and says how long it waited
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local task = require("@lute/task")
      local waited = task.wait(time.duration.milliseconds(20))
      print(typeof(waited), waited >= 0.02)
      """
    When I run neoc run --allow @lute/time --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `number	true`

  Scenario: task.wait still takes a number of seconds
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local waited = task.wait(0.02)
      print(waited >= 0.02)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `true`

  Scenario: task.wait with nothing, or nil, yields and returns a number
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local ran = 0
      task.defer(function() ran += 1 end)
      local first = task.wait()
      local afterFirst = ran
      task.defer(function() ran += 1 end)
      local second = task.wait(nil)
      print(typeof(first), first >= 0, typeof(second), second >= 0, afterFirst, ran)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `number	true	number	true	1	2`

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: task.wait of a time that is not a number or a duration yields and returns a number
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local ran = 0
      task.defer(function() ran += 1 end)
      local text = task.wait("later")
      local afterText = ran
      task.defer(function() ran += 1 end)
      local flag = task.wait(true)
      print(text >= 0, flag >= 0, afterText, ran)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `true	true	1	2`

  Scenario: task.wait of less than a millisecond still yields
    The exact time (a time is cut to whole milliseconds, so this one is none) is proved on a paused clock in the unit
    tests; here only that the wait gives the queued threads their turn first.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.defer(function()
      	print("deferred")
      end)
      task.wait(0.0004)
      print("waited")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      deferred
      waited
      """

  @lute-bug
  Scenario: A negative wait yields and returns a number
    Lute's conversion of a negative time to milliseconds is undefined behaviour; neoc waits no time (proved on a
    paused clock in the unit tests), which is what the pinned macOS Lute was seen to do. See `.issues/lute/a-negative-wait-converts-with-undefined-behaviour.md`.

    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      local ran = false
      task.defer(function() ran = true end)
      local waited = task.wait(-1)
      print(waited >= 0, ran)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `true	true`

  Scenario: An instant is refused as Lute refuses it, naming what it is
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local task = require("@lute/task")
      print(pcall(task.wait, time.now()))
      print(pcall(task.delay, time.now(), function() end))
      """
    When I run neoc run --allow @lute/time --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      false	invalid argument #1 to 'wait' (duration expected, got instant)
      false	invalid argument #1 to 'delay' (duration expected, got instant)
      """
