Feature: Select what a change can affect
  CI runs scripts/affected.py to learn which suites a change needs, so a change is tested for what it can break and
  nothing else. Each scenario builds a small Git repository shaped like the workspace, commits a change and runs the
  selector the way the shared action does: `affected.py --base <sha> --head <sha>`.

  Background:
    Given a workspace with the crates neoc-vm-core, neoc, neoc-module and neocloud
    And neoc depends on neoc-vm-core
    And the base commit is made

  Scenario: A source change selects its crate and what depends on it
    When I change "crates/neoc-vm-core/src/lib.rs"
    Then the packages are "neoc, neoc-vm-core"
    And the neoc spec runs
    And the neocloud spec does not run

  Scenario: A change to documentation only runs no suite
    When I change "README.md"
    And I change "crates/neoc/README.md"
    And I change "crates/neoc/docs/guide.md"
    Then the change is documentation only
    And no package is selected
    And the neoc spec does not run

  Scenario: An embedded template that is Markdown is an input of its crate
    When I change "crates/neoc/templates/app/README.md"
    Then the change is not documentation only
    And the packages are "neoc"
    And the neoc spec runs

  Scenario: A package's root README that its source embeds is an input of the crate
    Given "crates/neoc/src/lib.rs" embeds "../README.md" with include_str!
    And the base commit is made again
    When I change "crates/neoc/README.md"
    Then the change is not documentation only
    And the packages are "neoc"

  Scenario Outline: An example the NeoCloud spec bundles or deploys also runs that spec
    When I change "examples/<example>/main.luau"
    Then the neoc spec runs
    And the neocloud spec runs

    Examples:
      | example    |
      | text_utils |
      | fast_hash  |

  Scenario: An example only the neoc spec uses leaves the NeoCloud spec alone
    When I change "examples/hash-tool/main.luau"
    Then the neoc spec runs
    And the neocloud spec does not run

  Scenario: The native fixture crate runs both specs although Cargo does not connect it to neoc
    When I change "crates/neoc-module/tests/fixture/src/lib.rs"
    Then the neoc spec runs
    And the neocloud spec runs
    And the packages are "neoc-module"

  Scenario: A story change runs the matching spec's traceability and the bench inventory
    When I change "crates/neocloud/requirements/stories/001-serve.md"
    Then the change is not documentation only
    And the neocloud spec runs
    And the neoc spec does not run
    And the bench is selected
    And no package is selected

  Scenario: Deleting a story still runs the matching spec
    When I delete "crates/neoc/requirements/stories/001-run.md"
    Then the neoc spec runs
    And the neocloud spec does not run
    And the bench is selected

  Scenario: Renaming a story is seen as a deletion and an addition
    When I rename "crates/neoc/requirements/stories/001-run.md" to "crates/neoc/requirements/stories/002-run.md"
    Then the neoc spec runs
    And the bench is selected

  Scenario: Renaming a source file selects the crate it left and the crate it joined
    When I rename "crates/neoc-vm-core/src/extra.rs" to "crates/neocloud/src/extra.rs"
    Then the packages are "neoc, neoc-vm-core, neocloud"

  Scenario: Deleting a source file selects its crate
    When I delete "crates/neoc/src/extra.rs"
    Then the packages are "neoc"

  Scenario: An unknown base runs everything
    When I run the selector with the base "0123456789abcdef0123456789abcdef01234567"
    Then everything runs because "is unknown"

  Scenario: A new branch with an all-zero base runs everything
    When I run the selector with the base "0000000000000000000000000000000000000000"
    Then everything runs because "is unknown"

  Scenario: A shared root runs everything
    When I change "Cargo.lock"
    Then everything runs because "is a shared root"
