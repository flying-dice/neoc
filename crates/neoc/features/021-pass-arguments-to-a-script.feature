@story-021
Feature: Pass arguments to a script
  As a product engineer
  I want to hand arguments to a script on the command line
  So that one script serves many runs

  Story: [021 Pass arguments to a script](../requirements/stories/021-pass-arguments-to-a-script.md)

  Background:
    Given a file `show.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat((_NEOC_ARGS :: { string }), "|"))
      """

  @ac-1
  Scenario: The arguments after the script reach it in _NEOC_ARGS, counted from 1
    Given a file `main.luau` containing:
      """
      print(#(_NEOC_ARGS :: { string }) .. "," .. (_NEOC_ARGS :: { string })[1] .. "," .. (_NEOC_ARGS :: { string })[2] .. "," .. tostring((_NEOC_ARGS :: { string })[0]) .. "," .. type(_NEOC_ARGS))
      """
    When I run neoc run main.luau a b
    Then stdout is `2,a,b,nil,table`

  @ac-2
  Scenario: With no arguments _NEOC_ARGS is nil, not an empty table
    When I run neoc run show.luau
    Then stdout is `nil`

  @ac-3
  Scenario: A package receives arguments the way a script does
    Given a zip archive `app.zip` holding the file `main.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat((_NEOC_ARGS :: { string }), "|"))
      """
    When I run neoc run app.zip a b
    Then stdout is `a|b`

  @ac-3
  Scenario: An inline snippet receives arguments the way a script does
    When I run neoc run -e 'print(table.concat((_NEOC_ARGS :: { string }), "|"))' a b
    Then stdout is `a|b`

  # a compiled executable is `app` on Unix and `app.exe` on Windows
  @ac-4 @unix
  Scenario Outline: A compiled executable takes every argument as the script's, not as neoc flags
    Given a file `app/main.luau` containing:
      """
      print(_NEOC_ARGS == nil and "nil" or table.concat((_NEOC_ARGS :: { string }), "|"))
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
  Scenario Outline: Every argument after the script is the script's, neoc's own flags and -- included, as lute run hands them over
    Given a file `main.luau` containing:
      """
      print(table.concat((_NEOC_ARGS :: { string }), "|"))
      print((pcall(require, "@neoc/fs")))
      """
    When I run neoc run --no-prompt main.luau <arguments>
    Then it exits with status 0
    And stdout is:
      """
      <printed>
      false
      """

    Examples:
      | arguments                          | printed                              |
      | --allow @neoc/fs -A                  | --allow\|@neoc/fs\|-A                   |
      | -- a                               | --\|a                                |
      | -h --help -e x other.luau          | -h\|--help\|-e\|x\|other.luau          |
      | --allow=@neoc/fs --no-prompt --eval  | --allow=@neoc/fs\|--no-prompt\|--eval   |

  @ac-5
  Scenario: An inline snippet takes every argument after its source, a path or -- included
    When I run neoc run -e 'print(table.concat((_NEOC_ARGS :: { string }), "|"))' -- show.luau --allow
    Then it exits with status 0
    And stdout is `--|show.luau|--allow`

  @ac-3 @ac-5
  Scenario: neoc's own flags go before the script, in any order among them
    Given a file `main.luau` containing:
      """
      print(tostring((pcall(require, "@neoc/fs"))) .. "," .. tostring(_NEOC_ARGS == nil))
      """
    When I run neoc run --no-prompt --allow @neoc/fs main.luau
    Then it exits with status 0
    And stdout is `true,true`

  @ac-8
  Scenario: The main chunk's ... is what was run, as given, then its arguments; -e is <eval>
    Given a file `dots.luau` containing:
      """
      print(select("#", ...) .. "|" .. table.concat({ ... }, "|"))
      """
    When I run neoc run ./dots.luau a "b c"
    Then it exits with status 0
    And stdout is `3|./dots.luau|a|b c`
    When I run neoc run -e 'print(select("#", ...) .. "|" .. table.concat({ ... }, "|"))' x
    Then it exits with status 0
    And stdout is `2|<eval>|x`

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
      | run --allow @lute/process lute.luau a b    | lute.luau\|a\|b |
      | run --allow @lute/process ./lute.luau      | ./lute.luau     |

  @ac-7
  Scenario: @lute/process.args holds the invocation whatever the script did to _NEOC_ARGS before requiring it
    Given a file `lute.luau` containing:
      """
      table.remove((_NEOC_ARGS :: { string }), 1)
      ;(_NEOC_ARGS :: { string })[1] = "changed"
      _NEOC_ARGS = { "replaced" }
      print(table.concat(require("@lute/process").args, "|"))
      """
    When I run neoc run --allow @lute/process lute.luau a b
    Then it exits with status 0
    And stdout is `lute.luau|a|b`

  @ac-7
  Scenario: An inline snippet is <eval> in @lute/process.args, as it is in its errors
    When I run neoc run --allow @lute/process -e 'print(table.concat(require("@lute/process").args, "|"))' a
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
    When I run neoc run --allow @lute/process app.zip a
    Then it exits with status 0
    And stdout is `app.zip|a`
