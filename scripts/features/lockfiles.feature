Feature: Check that the lockfiles outside the workspace record the workspace version
  The examples, the module kit's example and the native fixture are Cargo projects of their own, whose committed
  Cargo.lock records workspace crates by path. A version bump that leaves one behind breaks `cargo build --locked` in
  it. The lint job runs `scripts/lockfiles.luau check`, which finds those lockfiles by searching the tracked files. Each
  scenario builds a small Git repository with a workspace crate and a project outside the workspace that depends on it
  by path, and runs the script on it as CI does.

  Background:
    Given a workspace whose crate neoc-module is at version 0.3.0
    And a project "examples/fast_hash" outside the workspace with a path dependency on neoc-module
    And the project "examples/fast_hash" has a current lockfile

  Scenario: Current lockfiles pass
    When I run the lockfile check
    Then it passes
    And it reports "examples/fast_hash/Cargo.lock: current"

  Scenario: A lockfile left at an old version fails, naming the file and the fix
    Given the lockfile of "examples/fast_hash" records neoc-module at version 0.2.0
    When I run the lockfile check
    Then it fails
    And it reports "examples/fast_hash/Cargo.lock: records neoc-module 0.2.0, but the workspace is at 0.3.0"
    And it reports "cargo update --workspace --manifest-path examples/fast_hash/Cargo.toml"

  Scenario: A lockfile that no longer matches its manifest fails through cargo, naming the file
    Given a workspace crate neoc-abi at version 0.3.0
    And the project "examples/fast_hash" also takes a path dependency on neoc-abi, without updating its lockfile
    When I run the lockfile check
    Then it fails
    And it reports "examples/fast_hash/Cargo.lock: `cargo fetch --locked` failed"

  Scenario: Every project is found by search, and one that records no workspace crate is left out
    Given a project "tooling/kit/example" outside the workspace with a path dependency on neoc-module
    And the project "tooling/kit/example" has a current lockfile
    And a project "examples/standalone" outside the workspace with no path dependency
    And the project "examples/standalone" has a current lockfile
    When I list the lockfile projects
    Then the projects are "examples/fast_hash, tooling/kit/example"
