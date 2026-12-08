Feature: Measure how much time has passed
  As a script author
  I want to take the time, and later ask how long ago that was
  So that I can time a step of my script and report how long it took

  Reference: Lute v1.0.0 `@lute/time` (`definitions/time.luau`, `lute/time/src/time.cpp`, which wins where they differ). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`)
  and in Lute's Linux image (`ghcr.io/luau-lang/lute:1.0.0`): the module has no answer of its own to a platform, so the two agree
  and no scenario needs a container.
  
  The clock is the monotonic clock (libuv's `uv_clock_gettime(UV_CLOCK_MONOTONIC)`): an instant has no calendar date, and only
  the difference between two is meaningful. A scenario therefore checks what must hold of the values, never the values themselves.
  `since`, `elapsed` and the difference of two instants are single-precision numbers, as in Lute.

  Scenario: The later of two instants compares as later and its distance is a duration
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local first = time.now()
      local second = time.now()
      show("typeof now", typeof(first))
      show("first <= second", first <= second)
      show("first < second or equal", first < second or first == second)
      show("second >= first", second >= first)
      show("same instant equal", first == first)
      local gap = second - first
      show("typeof the difference", typeof(gap))
      show("difference is not negative", gap:toSeconds() >= 0)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      typeof now instant
      first <= second true
      first < second or equal true
      second >= first true
      same instant equal true
      typeof the difference duration
      difference is not negative true
      """

  Scenario: An earlier instant minus a later one is a span below zero
    The span has no sign of its own: it is a duration whose parts are negative, so it prints in a form no duration made
    by the module does.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local first = time.now()
      local second = time.now()
      show("later minus earlier is not below zero", (second - first):toSeconds() >= 0)
      show("earlier minus later is not above zero", (first - second):toSeconds() <= 0)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      later minus earlier is not below zero true
      earlier minus later is not above zero true
      """

  Scenario: An instant says how long ago it was, in seconds
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local start = time.now()
      show("since is a number", typeof(time.since(start)))
      show("since is not negative", time.since(start) >= 0)
      show("elapsed is a number", typeof(start:elapsed()))
      show("elapsed is not negative", start:elapsed() >= 0)
      local later = time.now()
      show("a later instant is no older", later:elapsed() <= start:elapsed())
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      since is a number number
      since is not negative true
      elapsed is a number number
      elapsed is not negative true
      a later instant is no older true
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: An instant is a value: it has a type and cannot be written
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local start = time.now()
      show("typeof", typeof(start))
      show("an unknown field", start.foo)
      local ok, message = pcall(function()
      	start.foo = 1
      end)
      show("write a field", tostring(ok) .. " " .. message)
      show("elapsed is shared", start.elapsed == time.now().elapsed)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      typeof instant
      an unknown field nil
      write a field false ./main.luau:11: attempt to index instant with 'foo'
      elapsed is shared true
      """

  # untyped: its calls are deliberately wrong: what is tested is the runtime refusing them
  @untyped
  Scenario: A call is refused in Lute's words when it is not given an instant
    `since` is named as the module names it and the methods as `Instant__elapsed` and `Instant__sub`; an instant has no `+` of its own, so Lute asks the duration's.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function refused(label, f)
      	local ok, message = pcall(f)
      	print(label .. " " .. tostring(ok) .. " " .. tostring(message))
      end

      local start = time.now()
      refused("since a number", function()
      	return time.since(1)
      end)
      refused("since nothing", function()
      	return time.since()
      end)
      refused("an instant minus a duration", function()
      	return start - duration.seconds(1)
      end)
      refused("an instant plus a duration", function()
      	return start + duration.seconds(1)
      end)
      refused("compare with a number", function()
      	return start < 1
      end)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      since a number false ./main.luau:10: invalid argument #1 to 'since' (instant expected, got number)
      since nothing false ./main.luau:13: missing argument #1 to 'since' (instant expected)
      an instant minus a duration false ./main.luau:16: invalid argument #2 to 'Instant__sub' (instant expected, got duration)
      an instant plus a duration false ./main.luau:19: invalid argument #1 to 'Duration__add' (duration expected, got instant)
      compare with a number false ./main.luau:22: attempt to compare instant < number
      """
