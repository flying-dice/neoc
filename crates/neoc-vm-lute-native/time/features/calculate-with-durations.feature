Feature: Add, subtract, scale and compare durations
  As a script author
  I want to add, subtract, multiply, divide and compare durations with the operators
  So that I can build a timeout from other timeouts and test one span against another

  Reference: Lute v1.0.0 `@lute/time` (`definitions/time.luau`, `lute/time/src/time.cpp`, which wins where they differ). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`)
  and in Lute's Linux image (`ghcr.io/luau-lang/lute:1.0.0`): the module has no answer of its own to a platform, so the two agree
  and no scenario needs a container.
  
  `-`, `*` and `/` leave a result of at least zero. Lute raises each part to zero on its own, so a result that goes below zero
  can keep a positive fraction (`1.2s - 2.1s` is `0.100000000`, a Lute bug neoc keeps: `.issues/lute/duration-subtraction-clamps-each-part-on-its-own.md`).

  Scenario: Durations add and subtract, carrying and borrowing across a second
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("1.5s + 0.7s", duration.milliseconds(1500) + duration.milliseconds(700))
      show("1.5s - 0.7s", duration.milliseconds(1500) - duration.milliseconds(700))
      show("999ms + 999999999ns + 1s", duration.seconds(1) + duration.milliseconds(999) + duration.nanoseconds(999999999))
      show("1s - 5ns", duration.seconds(1) - duration.nanoseconds(5))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      1.5s + 0.7s 2.200000000
      1.5s - 0.7s 0.800000000
      999ms + 999999999ns + 1s 2.998999999
      1s - 5ns 0.999999995
      """

  Scenario: A duration scales by a number
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local span = duration.create(90061, 123456789)
      show("* 2", span * 2)
      show("/ 2", span / 2)
      show("* 0.5", span * 0.5)
      show("* 0", span * 0)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      * 2 180122.246913578
      / 2 45030.561728394
      * 0.5 45030.561728394
      * 0 0.000000000
      """

  # untyped: it scales by a string: Lute's types refuse it, and the runtime takes it as its text
  @untyped
  Scenario: A factor given as text is read as its number
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local span = time.duration.create(90061, 123456789)
      print(tostring(span * "0x2"))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is `180122.246913578`

  Scenario: A result below zero is raised to zero
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local span = duration.seconds(3)
      show("* -1", span * -1)
      show("3s - 5s", span - duration.seconds(5))
      show("3s - 3s", span - span)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      * -1 0.000000000
      3s - 5s 0.000000000
      3s - 3s 0.000000000
      """

  Scenario: Lute raises each part of a subtraction to zero on its own (a Lute bug that neoc keeps)
    A fraction survives where the whole seconds fell below zero.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("1.2s - 2.1s", duration.milliseconds(1200) - duration.milliseconds(2100))
      show("1s - 1.5s", duration.seconds(1) - duration.milliseconds(1500))
      show("1s - 1s5ns", duration.create(1, 0) - duration.create(1, 5))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      1.2s - 2.1s 0.100000000
      1s - 1.5s 0.500000000
      1s - 1s5ns 0.999999995
      """

  @neoc-only
  Scenario: Dividing by zero reaches the largest span (neoc's answer; Lute's is undefined)
    The quotient is infinite, and Lute converts it to `int64_t`, which C++ leaves undefined: arm64 saturates to the largest
    count, as neoc does, and x86-64 can give the smallest, which Lute then raises to `0.000000000`
    (`.issues/lute/dividing-a-duration-by-zero-is-undefined.md`). This scenario pins neoc's answer for a positive duration divided by `+0` (a positive-infinite quotient, saturated) and is not compared with Lute; a NaN or negative-infinite quotient is not covered by this guarantee.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("1s / 0", duration.seconds(1) / 0)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is `1s / 0 9223372036.854775808`

  Scenario: Durations compare
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local one, two = duration.seconds(1), duration.seconds(2)
      show("1s == 1s", one == duration.milliseconds(1000))
      show("1s ~= 2s", one ~= two)
      show("1s < 2s", one < two)
      show("2s <= 2s", two <= duration.seconds(2))
      show("2s > 1s", two > one)
      show("1s >= 2s", one >= two)
      show("1s < 1s and 1ns", one < duration.create(1, 1))
      show("equal across types", (one :: unknown) == 1)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      1s == 1s true
      1s ~= 2s true
      1s < 2s true
      2s <= 2s true
      2s > 1s true
      1s >= 2s false
      1s < 1s and 1ns true
      equal across types false
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: An operator is refused in Lute's words when an operand is the wrong type
    The metamethods are named `Duration__add`, `Duration__mul` and so on; a comparison of a duration with another type is Luau's own message.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function refused(label, f)
      	local ok, message = pcall(f)
      	print(label .. " " .. tostring(ok) .. " " .. tostring(message))
      end

      local span = duration.seconds(1)
      refused("add a number", function()
      	return span + 1
      end)
      refused("multiply by a duration", function()
      	return span * span
      end)
      refused("compare with a number", function()
      	return span < 1
      end)
      refused("concatenate", function()
      	return span .. "s"
      end)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      add a number false ./main.luau:10: invalid argument #2 to 'Duration__add' (duration expected, got number)
      multiply by a duration false ./main.luau:13: invalid argument #2 to 'Duration__mul' (number expected, got duration)
      compare with a number false ./main.luau:16: attempt to compare duration < number
      concatenate false ./main.luau:19: attempt to concatenate duration with string
      """
