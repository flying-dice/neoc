Feature: Hand a duration to the modules that take one, and read one back
  As a script author
  I want `task.wait` to take a duration and `fs.stat` to give a file's times as durations
  So that the one kind of span works wherever a module speaks of time

  Reference: Lute v1.0.0 `@lute/time` with `@lute/task` (`wait` and `delay` read a `Duration`) and `@lute/fs` (`stat` gives
  `created`, `accessed` and `modified` as durations since the epoch). Each expected output is what Lute v1.0.0 prints for the
  same script, checked with the pinned macOS Lute (`scripts/lute.sh run main.luau`) and in Lute's Linux image. Each module
  is granted on its own: the script asks for `@lute/time`, `@lute/task` and `@lute/fs`.

  Scenario: task.wait waits for a duration and says how long it waited
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local task = require("@lute/task")
      local waited = task.wait(time.duration.milliseconds(5))
      print(typeof(waited), waited >= 0)
      """
    When I run neoc run --allow @lute/time --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is `number	true`

  Scenario: A file's times are durations since the epoch
    Given a file `main.luau` containing:
      """
      local time = require("@lute/time")
      local fs = require("@lute/fs")
      local stat = fs.stat("main.luau")
      print(typeof(stat.created), typeof(stat.accessed), typeof(stat.modified))
      print(stat.modified:toSeconds() > 1e9, stat.modified:toSeconds() < 4e9, stat.modified:subsecnanos() >= 0)
      print(stat.modified == stat.modified, stat.modified > time.duration.days(365))
      """
    When I run neoc run --allow @lute/time --allow @lute/fs main.luau
    Then it exits with status 0
    And stdout is:
      """
      duration	duration	duration
      true	true	true
      true	true
      """
