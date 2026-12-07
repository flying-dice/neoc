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
