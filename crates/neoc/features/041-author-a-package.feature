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
    And the file `bdd_luau/init.luau` mentions `@self/bdd_luau`
    And the file `bdd_luau/.gitattributes` mentions `/.luaurc export-ignore`
    When I run neoc init bdd_native --kind rust-lib
    Then it exits with status 0
    And the file `bdd_native/Cargo.toml` mentions `crate-type = ["cdylib"]`
    And the file `bdd_native/.github/workflows/release.yml` mentions `native-module-release.yml@`
    And the file `bdd_native/types/bdd_native.d.luau` mentions `greet`

  @ac-2
  Scenario Outline: Discover the share and versioned release commands without signing in
    When I run neoc github <action> --help
    Then it exits with status 0
    And stdout contains `<action>`

    Examples:
      | action  |
      | share   |
      | publish |

  @ac-3 @ac-4 @ac-5
  Scenario: Refuse an incomplete package or an unavailable GitHub repository before publishing
    When an author tries to publish incomplete commits and receives GitHub API errors
    Then it exits with status 0
    And stdout contains `the shared branch and release tags were preserved`

  @ac-3 @ac-4 @ac-5
  Scenario: A customer installs a published Luau version from the author's Git revision
    When a Luau author shares, publishes twice and installs from a local GitHub fixture
    Then it exits with status 0
    And stdout contains `draft and Git refs preserved`
    And stdout contains `published the beta as a prerelease`
    And stdout contains `hello, customer`

  @ac-3 @ac-6 @ac-035-4 @ac-035-6 @slow @unix
  Scenario: A customer installs and grants the library built from a published native revision
    When a native author shares, publishes twice and installs from a local GitHub fixture
    Then it exits with status 0
    And stdout contains `draft and Git refs preserved`
    And stdout contains `detected a changed release after a successful workflow`
    And stdout contains `verified a legacy release with retained workflow evidence`
    And stdout contains `reported the missing tag workflow without publishing a release`
    And stdout contains `kept the beta tag off a stable-only workflow`
    And stdout contains `hello, customer`
