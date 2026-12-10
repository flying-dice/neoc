@story-040
Feature: Keep a project intact when a package source is unreadable
  Story: [040 Install a package by name](../requirements/stories/040-install-a-package-by-name.md)

  @ac-1 @ac-2 @ac-3
  Scenario Outline: Reject release text that cannot be decoded
    Given the package host has <document> with invalid UTF-8
    When I run neoc install <package> --target linux_x64
    Then it exits with status 1
    And stderr says `utf-8`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist

    Examples:
      | document          | package               |
      | a source manifest | example/ink@v1        |
      | a native checksum | example/colour@v1.2.3 |

  @ac-1 @ac-3
  Scenario: Preserve a project manifest that lacks a package name
    Given the paint release depends on pigment under the alias batteries
    And a file `loom.config.luau` containing:
      """
      return {package = {version = "1.0.0"}}
      """
    And I record the file `loom.config.luau`
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `missing field`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `Packages` does not exist

  @ac-1 @ac-3
  Scenario: Identify a release lookup when the package host is offline
    Given the paint release depends on pigment under the alias batteries
    When the package release host goes offline
    And I run neoc install example/paint
    Then it exits with status 1
    And stderr says `/repos/example/paint/releases/latest`
    And the file `Packages` does not exist

  @ac-1 @ac-3 @ac-6
  Scenario: Report an unusable API credential before making a request
    Given the GitHub API credential cannot form an HTTP header
    When I run neoc install example/ink
    Then it exits with status 1
    And stderr says `builder error`
    And the file `Packages` does not exist

  @linux @ac-1 @ac-3
  Scenario: Report when process limits prevent the download client from starting
    When I install a package with four available file descriptors
    Then it exits with status 1
    And stderr says `builder error`
    And the file `Packages` does not exist
