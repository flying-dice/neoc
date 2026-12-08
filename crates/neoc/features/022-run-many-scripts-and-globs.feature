@story-022
Feature: Run scripts from the command line
  As a product engineer or CI author
  I want to run a script by naming it, as I would with Lute
  So that `neoc main.luau` does what `lute main.luau` does

  Story: [022 Run a script by naming it](../requirements/stories/022-run-many-scripts-and-globs.md)

  Background:
    Given a file `show.luau` containing:
      """
      print("ran show: " .. (_NEOC_ARGS == nil and "nil" or table.concat(_NEOC_ARGS :: { string }, "|")))
      """

  @ac-1
  Scenario: A file named first runs as neoc run does, with every later argument its own
    When I run neoc show.luau a b
    Then it exits with status 0
    And stdout is `ran show: a|b`

  @ac-1
  Scenario: With no arguments the file runs as it does under neoc run
    When I run neoc show.luau
    Then it exits with status 0
    And stdout is `ran show: nil`

  @ac-1
  Scenario: Flags and paths after the file are the script's arguments, not neoc's
    Given a file `other.luau` containing:
      """
      print("ran other")
      """
    When I run neoc show.luau other.luau --allow @neoc/fs -A
    Then it exits with status 0
    And stdout is `ran show: other.luau|--allow|@neoc/fs|-A`

  @ac-1
  Scenario: A subcommand or a flag named first keeps its meaning
    When I run neoc --bogus show.luau
    Then it exits with status 2
    And stdout does not contain `ran show`
    When I run neoc run show.luau a
    Then it exits with status 0
    And stdout is `ran show: a`

  @ac-1
  Scenario: A first word that is no subcommand and names no script stays an unknown subcommand
    When I run neoc bogus
    Then it exits with status 2
    And stderr says `bogus`
    When I run neoc build show.luau
    Then it exits with status 2

  @ac-1
  Scenario: An existing file named first runs whatever its name
    Given a file `script` containing:
      """
      print("ran script")
      """
    When I run neoc script
    Then it exits with status 0
    And stdout is `ran script`

  @ac-1
  Scenario Outline: A file named first that does not exist fails as neoc run does
    When I run neoc <name>
    Then it exits with status 1
    And stderr says `<name>`
    When I run neoc run <name>
    Then it exits with status 1
    And stderr says `<name>`

    Examples:
      | name         |
      | missing.luau |
      | missing.LUA  |
      | .luau        |

  @ac-2
  Scenario: neoc run takes one script: a second path after it is the script's argument
    Given a file `other.luau` containing:
      """
      print("ran other")
      """
    When I run neoc run show.luau other.luau
    Then it exits with status 0
    And stdout is `ran show: other.luau`

  @ac-2
  Scenario: A pattern is a path like any other, not expanded by neoc
    When I run neoc run 's*.luau'
    Then it exits with status 1
    And stderr says `s*.luau`
    And stdout does not contain `ran show`
