Feature: Make a duration
  As a script author
  I want to make a span of time from a count of nanoseconds, microseconds, milliseconds, seconds, minutes, hours, days or weeks
  So that I can say how long to wait, or how long something took, in the unit I think in

  Reference: Lute v1.0.0 `@lute/time` (`definitions/time.luau`, `lute/time/src/time.cpp`, which wins where they differ). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`)
  and in Lute's Linux image (`ghcr.io/luau-lang/lute:1.0.0`): the module has no answer of its own to a platform, so the two agree
  and no scenario needs a container.
  
  A duration prints as whole seconds and nine digits of nanoseconds. Lute's `luaL_checkinteger` is 32-bit, so its `create` and
  `nanoseconds` saturate a count past 2147483647 (a Lute bug, `.issues/lute/duration-create-and-nanoseconds-take-a-32-bit-integer.md`);
  neoc takes the whole count, as the C++ comment intends, and the scenario below says what each prints.

  Scenario: Each unit makes a duration of that many of it
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("nanoseconds(42)", duration.nanoseconds(42))
      show("microseconds(5.5)", duration.microseconds(5.5))
      show("milliseconds(1500)", duration.milliseconds(1500))
      show("seconds(2.25)", duration.seconds(2.25))
      show("minutes(1.5)", duration.minutes(1.5))
      show("hours(0.5)", duration.hours(0.5))
      show("days(1.5)", duration.days(1.5))
      show("weeks(0.25)", duration.weeks(0.25))
      show("seconds(0)", duration.seconds(0))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      nanoseconds(42) 0.000000042
      microseconds(5.5) 0.000005500
      milliseconds(1500) 1.500000000
      seconds(2.25) 2.250000000
      minutes(1.5) 90.000000000
      hours(0.5) 1800.000000000
      days(1.5) 129600.000000000
      weeks(0.25) 151200.000000000
      seconds(0) 0.000000000
      """

  Scenario: create takes seconds and a nanosecond part, and carries a part past a second
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("create(3, 5)", duration.create(3, 5))
      show("create(1, 1500000000)", duration.create(1, 1500000000))
      show("create(2.9, 7.9)", duration.create(2.9, 7.9))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      create(3, 5) 3.000000005
      create(1, 1500000000) 2.500000000
      create(2.9, 7.9) 2.000000007
      """

  Scenario: A count past a second is split into seconds and a fraction
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("nanoseconds(1500000000)", duration.nanoseconds(1500000000))
      show("microseconds(2500000)", duration.microseconds(2500000))
      show("microseconds(1000001)", duration.microseconds(1000001))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      nanoseconds(1500000000) 1.500000000
      microseconds(2500000) 2.500000000
      microseconds(1000001) 1.000001000
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A count given as text is read as Luau reads a number
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("seconds(\"2\")", duration.seconds("2"))
      show("seconds(\"0x10\")", duration.seconds("0x10"))
      show("seconds(\" 3 \")", duration.seconds(" 3 "))
      show("create(\"1\", \"2\")", duration.create("1", "2"))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      seconds("2") 2.000000000
      seconds("0x10") 16.000000000
      seconds(" 3 ") 3.000000000
      create("1", "2") 1.000000002
      """

  Scenario: Lute splits a count of microseconds only when it is past a second, so one second of them is not carried (a Lute bug that neoc keeps)
    `.issues/lute/duration-microseconds-of-a-second-is-not-carried.md` logs it: the nanoseconds part of the result is 1000000000.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("microseconds(1000000)", duration.microseconds(1000000))
      show("equals seconds(1)", duration.microseconds(1000000) == duration.seconds(1))
      show("microseconds(1000000) + nanoseconds(0)", duration.microseconds(1000000) + duration.nanoseconds(0))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      microseconds(1000000) 0.1000000000
      equals seconds(1) false
      microseconds(1000000) + nanoseconds(0) 1.000000000
      """

  Scenario: Lute saturates a count past 2147483647 in `create` and `nanoseconds` (a Lute bug); neoc takes the whole count
    Lute prints `2.147483647`, `2.147483647`, `2147483647.000000000` and `3.147483647` for these four; neoc's answers are the whole counts.
    This scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("nanoseconds(3e9)", duration.nanoseconds(3e9))
      show("nanoseconds(2147483648)", duration.nanoseconds(2147483648))
      show("create(3e9, 0)", duration.create(3e9, 0))
      show("create(1, 3e9)", duration.create(1, 3e9))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      nanoseconds(3e9) 3.000000000
      nanoseconds(2147483648) 2.147483648
      create(3e9, 0) 3000000000.000000000
      create(1, 3e9) 4.000000000
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A call that is refused is refused in Lute's words, one for each documented error
    Lute names the function (`create`, `seconds`) and what it got (`got string`, `got instant`), and a missing argument as missing.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function refused(label, f)
      	local ok, message = pcall(f)
      	print(label .. " " .. tostring(ok) .. " " .. tostring(message))
      end

      refused("negative count", function()
      	return duration.seconds(-1)
      end)
      refused("negative component", function()
      	return duration.create(1, -1)
      end)
      refused("too large", function()
      	return duration.hours(1e300)
      end)
      refused("not a number", function()
      	return duration.milliseconds("ten")
      end)
      refused("no count", function()
      	return duration.create(1)
      end)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      negative count false ./main.luau:9: duration cannot be negative
      negative component false ./main.luau:12: duration components cannot be negative
      too large false ./main.luau:15: duration is too large
      not a number false ./main.luau:18: invalid argument #1 to 'milliseconds' (number expected, got string)
      no count false ./main.luau:21: missing argument #2 to 'create' (number expected)
      """
