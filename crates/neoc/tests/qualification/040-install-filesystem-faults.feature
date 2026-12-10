@story-040 @ac-3 @linux @untyped
Feature: Recover package installations from operating-system failures
  Story: [040 Install a package by name](../../requirements/stories/040-install-a-package-by-name.md)
  Run this qualification explicitly on Linux with strace.

  Scenario Outline: Diagnose the failed filesystem operation and preserve recoverable project data
    Given the paint release depends on pigment under the alias batteries
    And an existing consumer project before a filesystem fault
    When the owner installs paint and Linux reports <fault>
    Then it exits with status 1
    And the filesystem outcome after <fault> preserves recoverable data

    Examples:
      | fault                               |
      | an unavailable file lock            |
      | a failed alias rename               |
      | a failed manifest restore           |
      | two failed restores                 |
      | a failed package directory cleanup  |

  Scenario: Use the retained original settings and finish installing after disk access is restored
    Given the paint release depends on pigment under the alias batteries
    And an existing consumer project before a filesystem fault
    And a file `main.luau` containing:
      """
      print(require("@mine"), require("@paint"))
      """
    When the owner installs paint and Linux reports two failed restores
    Then it exits with status 1
    When I restore the original manifest from the recovery directory named in the error
    And I run neoc install example/paint
    Then it exits with status 0
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout contains `123`
    And stdout contains `ultramarine`
