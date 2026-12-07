Feature: Wait for a duration
  As a script author
  I want `task.wait` to take a duration, and to be told plainly when I hand it something else
  So that a span made with `@lute/time` works as the time to wait, and a mistake is easy to read

  Reference: Lute v1.0.0 `@lute/task` (`lute/task/src/task.cpp`, `lua_wait`): `wait` takes nothing, `nil`, a number of
  seconds, or a `Duration` (`luaL_checkudata` of the `duration` type). `time.now()` is an `Instant`, which Lute refuses:
  `task.wait(time.now())` is an error in Lute too, not a wait. Each expected output is what the pinned macOS Lute prints
  for the same script (`scripts/lute.sh run main.luau`). The script asks for `@lute/time` and `@lute/task`.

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
