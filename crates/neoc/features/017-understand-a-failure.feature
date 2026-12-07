@story-017
Feature: Understand a failure from its message
  As a product engineer or someone reading a CI log
  I want a failure to say what happened and where
  So that I never have to read neoc's source to fix a run

  Story: [017 Understand a failure from its message](../requirements/stories/017-understand-a-failure.md)

  @ac-8
  Scenario: A runtime error in the script names its file and line as Lute does
    Given a file `main.luau` containing:
      """
      local t = nil
      print(t.field)
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `main.luau:2: attempt to index nil with 'field'`
    And stderr does not contain `[string`

  @ac-8
  Scenario Outline: A runtime error in a file the script requires names that file and line
    Given a file `lib/broken.luau` containing:
      """
      local t = nil
      return t.field
      """
    And a file `main.luau` containing:
      """
      require(<name>)
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `lib/broken.luau:2: attempt to index nil with 'field'`
    And stderr does not contain `[string`

    Examples:
      | name             |
      | "./lib/broken"   |
      | "lib.broken"     |

  @ac-8
  Scenario: An error in an inline snippet names <eval> and its line
    When I run neoc run -e 'local t = nil; print(t.field)'
    Then it exits with status 1
    And stderr says `<eval>:1: attempt to index nil with 'field'`

  # decision 034: a module's table error passes through require unchanged, and the failure still names the module
  @ac-8
  Scenario: A table a required module raises and nothing catches still names that module's file and line
    Given a file `config.luau` containing:
      """
      local settings = {}
      -- a typed error, raised at the top level
      error({ kind = "not_found" })
      """
    And a file `main.luau` containing:
      """
      local config = require("./config")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `./config.luau:3`
    And stderr says `./main.luau:1`
    And stderr says `stacktrace:`

  # Lute prints `unknown error while running module` for the message (it ignores `__tostring`), then the same frames
  @ac-8
  Scenario: A table with a __tostring that a required module raises and nothing catches still names that module's file and line
    Given a file `config.luau` containing:
      """
      local settings = {}
      -- a typed error with a message of its own
      error(setmetatable({ kind = "not_found" }, { __tostring = function() return "config not found" end }))
      """
    And a file `main.luau` containing:
      """
      local config = require("./config")
      """
    When I run neoc run main.luau
    Then it exits with status 1
    And stderr says `config not found [C] function error ./config.luau:3 stacktrace: [C] function require ./main.luau:1`

  # the frames are those of the load the main thread waited for, not of a later load that raised the same table
  @ac-8
  Scenario: A thread that waited for a module another thread loaded names that module when the table it raised goes uncaught
    Given a file `failure.luau` containing:
      """
      return { kind = "not_found" }
      """
    And a file `a.luau` containing:
      """
      local task = require("@lute/task")
      local failure = require("./failure")
      task.wait(0.05)
      error(failure)
      """
    And a file `b.luau` containing:
      """
      local failure = require("./failure")
      error(failure)
      """
    And a file `main.luau` containing:
      """
      local task = require("@lute/task")
      task.spawn(function()
        -- this task loads ./a, catches its failure and loads ./b before the main thread runs again
        pcall(require, "./a")
        pcall(require, "./b")
      end)
      require("./a")
      """
    When I run neoc run --allow @lute/task main.luau
    Then it exits with status 1
    And stderr says `[C] function error ./a.luau:4 stacktrace: [C] function require ./main.luau:7`
    And stderr does not contain `./b.luau`
