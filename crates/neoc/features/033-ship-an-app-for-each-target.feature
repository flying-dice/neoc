@story-033
Feature: Ship an app for each target
  As an app developer
  I want to name the neoc release and the platforms I target and build once
  So that I get one sealed file per platform that runs there with nothing to install and nothing to resolve

  Story: [033 Ship an app for each target](../requirements/stories/033-ship-an-app-for-each-target.md)

  The builds that write archives, and the byte-for-byte checks, depend on the release and the machine, so they are in
  `tests/ntar.rs` (they run on Linux and on Windows). These scenarios are the refusals every machine gives the same way.

  @ac-1
  Scenario: A folder that is not a project is named as the cause
    When I run neoc build
    Then it exits with status 1
    And stderr says `loom.config.luau`
    And the file `dist` does not exist

  @ac-1
  Scenario: A manifest with no neoc table does not say what to build
    Given a file `loom.config.luau` containing:
      """
      return { package = { name = "hasher", version = "1.0.0" } }
      """
    When I run neoc build
    Then it exits with status 1
    And stderr says `no neoc table`

  @ac-1
  Scenario: The release the app targets is the one that builds it
    Given a file `loom.config.luau` containing:
      """
      return {
          package = { name = "hasher", version = "1.0.0" },
          neoc = { runtime = "0.0.1", entry = "main.luau" },
      }
      """
    And a file `main.luau` containing:
      """
      print("hello")
      """
    When I run neoc build
    Then it exits with status 1
    And stderr says `targets neoc 0.0.1`
    And the file `dist` does not exist

  @ac-1
  Scenario: A target that is not one is refused, naming the ones that are
    Given a file `loom.config.luau` containing:
      """
      return {
          package = { name = "hasher", version = "1.0.0" },
          neoc = { runtime = "0.0.1", entry = "main.luau", targets = { "beos" } },
      }
      """
    When I run neoc build
    Then it exits with status 1
    And stderr says `'beos' is not a target`

  @ac-7
  Scenario: A manifest is read as data and never runs the project's code
    Given a file `loom.config.luau` containing:
      """
      return require("@lute/fs")
      """
    When I run neoc build
    Then it exits with status 1
    And stderr says `loom.config.luau`
    And the file `dist` does not exist
