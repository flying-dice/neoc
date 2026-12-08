Feature: Read a duration in the unit I need
  As a script author
  I want to read a duration as nanoseconds, microseconds, milliseconds, seconds, minutes, hours, days or weeks
  So that I can print it, log it or hand it to something that wants a number

  Reference: Lute v1.0.0 `@lute/time` (`definitions/time.luau`, `lute/time/src/time.cpp`, which wins where they differ). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`)
  and in Lute's Linux image (`ghcr.io/luau-lang/lute:1.0.0`): the module has no answer of its own to a platform, so the two agree
  and no scenario needs a container.
  
  `toDays` and `toWeeks` and the `subsec` readings are whole numbers (Lute pushes an integer); the others keep a fraction.

  Scenario: A duration reads in each unit
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local span = duration.create(90061, 123456789)
      show("toNanoseconds", span:toNanoseconds())
      show("toMicroseconds", span:toMicroseconds())
      show("toMilliseconds", span:toMilliseconds())
      show("toSeconds", span:toSeconds())
      show("toMinutes", span:toMinutes())
      show("toHours", span:toHours())
      show("toDays", span:toDays())
      show("toWeeks", span:toWeeks())
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      toNanoseconds 90061123456789
      toMicroseconds 90061123456
      toMilliseconds 90061123
      toSeconds 90061.123456789
      toMinutes 1501.0187242798168
      toHours 25.016978737996947
      toDays 1
      toWeeks 0
      """

  Scenario: The part of a duration under a second reads in nanoseconds, microseconds and milliseconds
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local span = duration.create(90061, 123456789)
      show("subsecnanos", span:subsecnanos())
      show("subsecmicros", span:subsecmicros())
      show("subsecmillis", span:subsecmillis())
      show("a whole second", duration.seconds(3):subsecnanos())
      show("under a microsecond", duration.nanoseconds(999):subsecmicros())
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      subsecnanos 123456789
      subsecmicros 123456
      subsecmillis 123
      a whole second 0
      under a microsecond 0
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: A duration is a value: it prints, has a type, and cannot be written
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local span = duration.milliseconds(2500)
      show("tostring", span)
      show("typeof", typeof(span))
      show("an unknown field", span.nothing)
      local ok, message = pcall(function()
      	span.foo = 1
      end)
      show("write a field", tostring(ok) .. " " .. message)
      local ok2, message2 = pcall(function()
      	span.toSeconds = 1
      end)
      show("replace a method", tostring(ok2) .. " " .. message2)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      tostring 2.500000000
      typeof duration
      an unknown field nil
      write a field false ./main.luau:12: attempt to index duration with 'foo'
      replace a method false ./main.luau:16: attempt to index duration with 'toSeconds'
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A reading is refused in Lute's words when it is not called on a duration
    Each message names the method as Lute does (`Duration__toSeconds`), after the calling line.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function refused(label, f)
      	local ok, message = pcall(f)
      	print(label .. " " .. tostring(ok) .. " " .. tostring(message))
      end

      local span = duration.seconds(1)
      refused("a number", function()
      	return span.toSeconds(1)
      end)
      refused("nothing", function()
      	return span.toNanoseconds()
      end)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      a number false ./main.luau:10: invalid argument #1 to 'Duration__toSeconds' (duration expected, got number)
      nothing false ./main.luau:13: missing argument #1 to 'Duration__toNanoseconds' (duration expected)
      """
