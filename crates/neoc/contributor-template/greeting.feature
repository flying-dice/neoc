# untyped: the reference module is compiled in the contributor checkout
@story-044 @ac-2 @untyped
Feature: Use my new neoc built-in
  Story: [044 Contribute a built-in module](../requirements/stories/044-contribute-a-built-in-module.md)

  Scenario: Access follows the module grant
    Given a file `main.luau` containing:
      """
      print(require("@neoc/greeting").hello())
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied for module "@neoc/greeting"`
    When I run neoc run --no-prompt --allow @neoc/greeting main.luau
    Then it exits with status 0
    And stdout is `hello`
