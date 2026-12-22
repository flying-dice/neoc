@story-024
Feature: Rely on the exit status and a clean shutdown
  As a CI author or someone wrapping neoc in a script
  I want a run's exit status and its cleanup to be predictable
  So that a pipeline can branch on the result and nothing is left running

  Story: [024 Rely on the exit status and a clean shutdown](../requirements/stories/024-rely-on-exit-status.md)

  @ac-2
  Scenario: A thread of @lute/task that fails is said on stderr and the run exits 1 after the others end
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.defer(function() error("the feed went away") end)
      task.defer(function() print("still runs") end)
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stdout is `still runs`
    And stderr says `the feed went away`

  @ac-3
  Scenario: A run waits for the tasks the script left, in Lute's order
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(0.05, function(what) print(what) end, "delayed")
      task.defer(function() print("deferred") end)
      task.spawn(function()
        print("spawned")
        task.wait(0.01)
        print("woke")
      end)
      print("main")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      spawned
      main
      deferred
      woke
      delayed
      """

  @ac-3
  Scenario: A @neoc/task task still waiting when the script returns is waited for, not cancelled
    Given a file `main.luau` containing:
      """
      local task = require("@neoc/task")
      task.spawn(function()
        task.wait(0.02)
        print("finished")
      end)
      print("returned")
      """
    When I run neoc run --allow @neoc/task main.luau
    Then it exits with status 0
    And stdout is:
      """
      returned
      finished
      """

  @ac-3
  Scenario: A script error ends the run at once, whatever its threads still wait for
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(30, function() print("never") end)
      error("stopped")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stderr says `stopped`
    And stdout does not contain `never`

  @ac-2
  Scenario: A @neoc/task task that fails while nothing awaits it is said when it fails, once
    Given a file `main.luau` containing:
      """
      local task = require("@neoc/task")
      task.spawn(function() error("the feed went away") end)
      task.delay(0.5, function() print("later") end)
      """
    When I start neoc run --allow @neoc/task main.luau
    And it says on stderr `the feed went away`
    And it prints `later`
    Then it ends within 10 seconds
    And it exits with status 1
    And stderr says `error in un-awaited task`

  @ac-7 @unix
  Scenario: Ctrl-C ends a run whose script does not wait for the shutdown signal, with status 130
    Given a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.delay(30, function() print("late") end)
      require("@lute/io").write("ready\n")
      """
    When I start neoc run --allow @lute/task,@lute/io main.luau
    And it prints `ready`
    And I send it SIGINT
    Then it ends within 10 seconds
    And it exits with status 130
    And stdout does not contain `late`

  @ac-7 @unix
  Scenario: SIGTERM ends a run whose background work never ends, with status 143
    Given a file `main.luau` containing:
      """
      local task = require("@neoc/task")
      task.spawn(function()
        while true do task.wait(0.05) end
      end)
      require("@lute/io").write("ready\n")
      """
    When I start neoc run --allow @neoc/task,@lute/io main.luau
    And it prints `ready`
    And I send it SIGTERM
    Then it ends within 10 seconds
    And it exits with status 143

  @ac-7 @unix
  Scenario: SIGTERM ends a run whose script never yields, with status 143
    Given a file `main.luau` containing:
      """
      require("@lute/io").write("ready\n")
      while true do end
      """
    When I start neoc run --allow @lute/io main.luau
    And it prints `ready`
    And I send it SIGTERM
    Then it ends within 10 seconds
    And it exits with status 143

  @ac-7 @unix
  Scenario: A second Ctrl-C ends a run whose script never yields, though something waits for the shutdown signal
    Given a file `main.luau` containing:
      """
      local workers = require("@neoc/workers")
      local task = require("@neoc/task")
      task.spawn(function()
        workers.on_shutdown():wait()
        print("cleaned up")
      end)
      require("@lute/io").write("ready\n")
      while true do end
      """
    When I start neoc run --allow @neoc/workers,@neoc/task,@lute/io main.luau
    And it prints `ready`
    And I send it SIGINT
    And it is still running after 1 second
    And I send it SIGINT
    Then it ends within 10 seconds
    And it exits with status 130
    And stdout does not contain `cleaned up`

  @ac-7 @unix
  Scenario: A script that waits for the shutdown signal cleans up before the run ends
    Given a file `main.luau` containing:
      """
      local workers = require("@neoc/workers")
      local task = require("@neoc/task")
      -- said once the wait below has begun, so the signal finds the script waiting
      task.defer(function() require("@lute/io").write("ready\n") end)
      workers.on_shutdown():wait()
      print("cleaned up")
      """
    When I start neoc run --allow @neoc/workers,@neoc/task,@lute/io main.luau
    And it prints `ready`
    And I send it SIGINT
    Then it ends within 10 seconds
    And it exits with status 0
    And stdout contains `cleaned up`

  @ac-7 @unix
  Scenario: A second Ctrl-C ends a run at once, whatever its cleanup still waits for
    Given a file `main.luau` containing:
      """
      local workers = require("@neoc/workers")
      local task = require("@neoc/task")
      -- said once the wait below has begun, so the signal finds the script waiting
      task.defer(function() require("@lute/io").write("ready\n") end)
      workers.on_shutdown():wait()
      require("@lute/io").write("cleaning up\n")
      task.wait(30)
      print("cleaned up")
      """
    When I start neoc run --allow @neoc/workers,@neoc/task,@lute/io main.luau
    And it prints `ready`
    And I send it SIGINT
    And it prints `cleaning up`
    And I send it SIGINT
    Then it ends within 10 seconds
    And it exits with status 130
    And stdout does not contain `cleaned up`

  @ac-9
  Scenario: A printed line reaches a pipe while the script still waits
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      print("early")
      while not fs.exists("go") do task.wait(0.05) end
      print("late")
      """
    When I start neoc run --allow @lute/task,@lute/fs main.luau
    And it prints `early`
    And I create the file `go`
    Then it ends within 10 seconds
    And it exits with status 0
    And stdout is exactly:
      """
      early
      late
      """

  @ac-9
  Scenario: A printed line reaches a file while the script still waits
    Given a file `main.luau` containing:
      """
      local fs = require("@lute/fs")
      local task = require("@lute/task")
      print("early")
      while not fs.exists("go") do task.wait(0.05) end
      print("late")
      """
    When neoc starts `run --allow @lute/task,@lute/fs main.luau` with its standard output the file `out.txt`
    And the file `out.txt` comes to contain `early`
    And I create the file `go`
    Then it ends within 10 seconds
    And it exits with status 0

  @ac-9 @unix
  Scenario Outline: Lines printed before <signal> are kept, though the script never waits
    Given a file `main.luau` containing:
      """
      print("first")
      print("second")
      require("@lute/io").write("ready\n")
      while true do end
      """
    When I start neoc run --allow @lute/io main.luau
    And it prints `ready`
    And I send it <signal>
    Then it ends within 10 seconds
    And stdout is exactly:
      """
      first
      second
      ready
      """

    Examples:
      | signal  |
      | SIGTERM |
      | SIGKILL |

  @ac-9
  Scenario: print and @lute/io.write reach a pipe in the order a script calls them
    Given a file `main.luau` containing:
      """
      local io = require("@lute/io")
      print("one")
      io.write("two\n")
      print("three", 3)
      io.write("four\n")
      """
    When I run neoc run --allow @lute/io main.luau
    Then it exits with status 0
    And stdout is exactly:
      """
      one
      two
      three	3
      four
      """
