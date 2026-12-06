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
    When I run neoc run main.luau --allow @lute/task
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
    When I run neoc run main.luau --allow @lute/task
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
  Scenario: A std:task task still waiting when the script returns is waited for, not cancelled
    Given a file `main.luau` containing:
      """
      local task = require("std:task")
      task.spawn(function()
        task.wait(0.02)
        print("finished")
      end)
      print("returned")
      """
    When I run neoc run main.luau --allow std:task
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
    When I run neoc run main.luau --allow @lute/task
    Then it exits with status 1
    And stderr says `stopped`
    And stdout does not contain `never`
