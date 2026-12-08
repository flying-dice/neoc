Feature: Find the module's functions and leave them as they are
  As a script author
  I want the module's table to hold what Lute's does and to stay as it is
  So that a script that works with Lute finds the same things

  Reference: Lute v1.0.0 `@lute/time` (`definitions/time.luau`, `lute/time/src/time.cpp`, which wins where they differ). Each expected
  output is what Lute v1.0.0 prints for the same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`)
  and in Lute's Linux image (`ghcr.io/luau-lang/lute:1.0.0`): the module has no answer of its own to a platform, so the two agree
  and no scenario needs a container.
  
  Lute's `getmetatable` on a duration or an instant answers `The metatable is locked`. neoc's engine answers `false` for a userdata
  (mlua refuses a script-visible `__metatable` on one), so the scenario for it is neoc's own, and story 030 records the difference.

  Scenario: The table holds now, since and duration, and duration holds the constructors
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local names = {}
      for name in time :: { [string]: unknown } do
      	table.insert(names, name)
      end
      table.sort(names)
      show("time", table.concat(names, ","))
      local constructors = {}
      for name in duration :: { [string]: unknown } do
      	table.insert(constructors, name)
      end
      table.sort(constructors)
      show("duration", table.concat(constructors, ","))
      show("now", typeof(time.now))
      show("since", typeof(time.since))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      time duration,now,since
      duration create,days,hours,microseconds,milliseconds,minutes,nanoseconds,seconds,weeks
      now function
      since function
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The module's table cannot be changed, and neither can the metatable of a value
    Lute answers `attempt to modify a readonly table` for each of the first two, and a `setmetatable` error naming the duration.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      local ok, message = pcall(function()
      	time.extra = 1
      end)
      show("add to time", tostring(ok) .. " " .. message)
      local ok2, message2 = pcall(function()
      	time.now = nil
      end)
      show("remove now", tostring(ok2) .. " " .. tostring(message2))
      local ok3, message3 = pcall(setmetatable, duration.seconds(1), {})
      show("setmetatable", tostring(ok3) .. " " .. message3)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      add to time false ./main.luau:8: attempt to modify a readonly table
      remove now false ./main.luau:12: attempt to modify a readonly table
      setmetatable false invalid argument #1 to 'setmetatable' (table expected, got duration)
      """

  # untyped: it deliberately writes to what is read-only: what is tested is the runtime refusing it
  @untyped
  Scenario: The table of constructors can be written to, as Lute's can
    Lute makes `time` read-only but not the `duration` table inside it; neoc matches.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      duration.extra = 1
      show("extra", duration.extra)
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is `extra 1`

  # untyped: it deliberately reaches for what neoc and Lute do not offer: what is tested is that it is absent
  @untyped
  Scenario: getmetatable of a duration or an instant is refused (neoc answers false where Lute answers its text)
    Lute prints `The metatable is locked` for each; neoc's engine locks a userdata's metatable with `false`.
    This scenario is neoc's, and is not compared with Lute.

    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local duration = time.duration
      local function show(label: string, value: unknown)
      	print(label .. " " .. tostring(value))
      end

      show("duration", getmetatable(duration.seconds(1)))
      show("instant", getmetatable(time.now()))
      """
    When I run neoc run --allow @lute/time main.luau
    Then it exits with status 0
    And stdout is:
      """
      duration false
      instant false
      """
