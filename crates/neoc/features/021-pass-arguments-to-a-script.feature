@story-021
Feature: Pass arguments to a script
  As a product engineer
  I want to hand arguments to a script on the command line
  So that one script serves many runs

  Story: [021 Pass arguments to a script](../requirements/stories/021-pass-arguments-to-a-script.md)

  Background:
    Given a file `show.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat(_NEOC_ARGS, "|"))
      """

  @ac-1
  Scenario: Arguments after -- reach the script in _NEOC_ARGS, counted from 1
    Given a file `main.luau` containing:
      """
      print(#_NEOC_ARGS .. "," .. _NEOC_ARGS[1] .. "," .. _NEOC_ARGS[2] .. "," .. tostring(_NEOC_ARGS[0]) .. "," .. type(_NEOC_ARGS))
      """
    When I run neoc run main.luau -- a b
    Then stdout is `2,a,b,nil,table`

  @ac-2
  Scenario Outline: With no arguments _NEOC_ARGS is nil, not an empty table
    When I run neoc run show.luau <separator>
    Then stdout is `nil`

    Examples:
      | separator |
      |           |
      | --        |

  @ac-3
  Scenario: A package receives arguments the way a script does
    Given a zip archive `app.zip` holding the file `main.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat(_NEOC_ARGS, "|"))
      """
    When I run neoc run app.zip -- a b
    Then stdout is `a|b`

  @ac-3
  Scenario: An inline snippet receives arguments the way a script does
    When I run neoc run -e 'print(table.concat(_NEOC_ARGS, "|"))' -- a b
    Then stdout is `a|b`

  # a compiled executable is `app` on Unix and `app.exe` on Windows
  @ac-4 @unix
  Scenario Outline: A compiled executable takes every argument as the script's, not as neoc flags
    Given a file `app/main.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat(_NEOC_ARGS, "|"))
      """
    And I have run neoc compile app
    When I run ./app/app <arguments>
    Then stdout is `<printed>`

    Examples:
      | arguments        | printed        |
      | one two          | one\|two       |
      | --allow x        | --allow\|x     |
      | -A --help run    | -A\|--help\|run |
      |                  | nil            |

  @ac-5
  Scenario: Arguments after -- are not read as neoc flags
    Given a file `main.luau` containing:
      """
      print(table.concat(_NEOC_ARGS, "|"))
      print((pcall(require, "std:fs")))
      """
    When I run neoc run main.luau -- --allow std:fs -A --no-prompt
    Then it exits with status 0
    And stdout is:
      """
      --allow|std:fs|-A|--no-prompt
      false
      """

  @ac-7
  Scenario Outline: @lute/process.args starts with what is run, as given, then the arguments, as Lute's does
    Given a file `lute.luau` containing:
      """
      print(table.concat(require("@lute/process").args, "|"))
      """
    When I run neoc <command>
    Then it exits with status 0
    And stdout is `<printed>`

    Examples:
      | command                                    | printed         |
      | run --allow @lute/process lute.luau -- a b | lute.luau\|a\|b |
      | run --allow @lute/process ./lute.luau      | ./lute.luau     |

  @ac-7
  Scenario: @lute/process.args holds the invocation whatever the script did to _NEOC_ARGS before requiring it
    Given a file `lute.luau` containing:
      """
      table.remove(_NEOC_ARGS, 1)
      _NEOC_ARGS[1] = "changed"
      _NEOC_ARGS = { "replaced" }
      print(table.concat(require("@lute/process").args, "|"))
      """
    When I run neoc run --allow @lute/process lute.luau -- a b
    Then it exits with status 0
    And stdout is `lute.luau|a|b`

  @ac-7
  Scenario: An inline snippet is <eval> in @lute/process.args, as it is in its errors
    When I run neoc run --allow @lute/process -e 'print(table.concat(require("@lute/process").args, "|"))' -- a
    Then it exits with status 0
    And stdout is `<eval>|a`

  @ac-7
  Scenario: A file run by naming it gives @lute/process.args as lute run does
    Given a file `lute.luau` containing:
      """
      print(table.concat(require("@lute/process").args, "|"))
      """
    And the environment variable `NEOC_ALLOW` is `@lute/process`
    When I run neoc lute.luau a b
    Then it exits with status 0
    And stdout is `lute.luau|a|b`

  @ac-7
  Scenario: A package gives its path first in @lute/process.args
    Given a zip archive `app.zip` holding the file `main.luau` containing:
      """
      print(table.concat(require("@lute/process").args, "|"))
      """
    When I run neoc run --allow @lute/process app.zip -- a
    Then it exits with status 0
    And stdout is `app.zip|a`
