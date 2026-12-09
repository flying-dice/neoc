@story-034
Feature: Run an app archive
  As an app developer or operator
  I want an app that cannot run here to be refused with a plain message before any of it runs
  So that neoc run and NeoCloud say the same thing

  Story: [034 Run an app archive](../requirements/stories/034-run-an-app-archive.md)

  The runs of a built app (the same output from the sources and from the archive, the grants, the other target, the
  other ABI, the built-in modules) need an archive built by this release, so they are in `tests/ntar.rs`.

  @ac-5
  Scenario: A package to install is not an app to run
    Given a file `hasher-1.0.0.lib.ntar` containing:
      """
      not an archive
      """
    When I run neoc run hasher-1.0.0.lib.ntar
    Then it exits with status 1
    And stderr says `hasher-1.0.0.lib.ntar is a package to install, not an app to run`

  @ac-1
  Scenario: A file that is not an app archive is refused before anything runs
    Given a file `hasher-1.0.0-linux_x64.app.ntar` containing:
      """
      print("THE APP RAN")
      """
    When I run neoc run hasher-1.0.0-linux_x64.app.ntar
    Then it exits with status 1
    And stdout does not contain `THE APP RAN`
    And stderr says `hasher-1.0.0-linux_x64.app.ntar`

  @ac-1
  Scenario: A missing archive is named
    When I run neoc run nothing-1.0.0-linux_x64.app.ntar
    Then it exits with status 1
    And stderr says `nothing-1.0.0-linux_x64.app.ntar`
