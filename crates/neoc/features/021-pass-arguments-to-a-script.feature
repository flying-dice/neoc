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
    # As a user I expect it to finish within 1,006 ms: ceil(5 x 201.0 ms), the accepted median of test_arguments_after_dashdash_are_in_neoc_args_from_1
    And it finishes within 1006 ms

  @ac-2
  Scenario Outline: With no arguments _NEOC_ARGS is nil, not an empty table
    When I run neoc run show.luau <separator>
    Then stdout is `nil`
    # As a user I expect it to finish within 2,143 ms: ceil(5 x 428.5 ms), the accepted median of test_with_no_arguments_neoc_args_is_nil_not_an_empty_table
    And it finishes within 2143 ms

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
    # As a user I expect it to finish within 2,126 ms: ceil(5 x 425.1 ms), the accepted median of test_a_package_and_eval_receive_arguments_the_same_way
    And it finishes within 2126 ms

  @ac-3
  Scenario: An inline snippet receives arguments the way a script does
    When I run neoc run -e 'print(table.concat(_NEOC_ARGS, "|"))' -- a b
    Then stdout is `a|b`
    # As a user I expect it to finish within 2,126 ms: ceil(5 x 425.1 ms), the accepted median of test_a_package_and_eval_receive_arguments_the_same_way
    And it finishes within 2126 ms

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
    # As a user I expect it to finish within 5,903 ms: ceil(5 x 1,180.4 ms), the accepted median of test_a_compiled_executable_takes_every_argument_as_the_scripts
    And it finishes within 5903 ms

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
    # As a user I expect it to finish within 993 ms: ceil(5 x 198.4 ms), the accepted median of test_arguments_after_dashdash_are_not_read_as_neoc_flags
    And it finishes within 993 ms
