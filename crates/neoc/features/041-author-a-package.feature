@story-041
Feature: Author a package
  As a package author
  I want to start a Luau or Rust/Cargo package with neoc init, with a public template for external native packages,
  then use neoc github commands to share the source and publish an installable version
  So that I can release a package others install by name using the same package format across hosts

  Story: [041 Author a package](../requirements/stories/041-author-a-package.md)

  @ac-1
  Scenario: Start a package with the requested project kind
    When I run neoc init bdd_luau --kind luau-lib
    Then it exits with status 0
    And the file `bdd_luau/bdd_luau.luau` mentions `function`
    When I run neoc init bdd_native --kind rust-lib
    Then it exits with status 0
    And the file `bdd_native/Cargo.toml` mentions `crate-type = ["cdylib"]`

  @ac-2
  Scenario Outline: Discover the share and versioned release commands without signing in
    When I run neoc github <action> --help
    Then it exits with status 0
    And stdout contains `<action>`

    Examples:
      | action  |
      | share   |
      | publish |
