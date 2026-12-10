# untyped: the scenarios resolve packages installed by the CLI, which the static projection cannot run
@story-040 @untyped
Feature: Install a package by name
  As a neoc developer
  I want to install a Luau or native package with one command, by its name
  So that my project can require it without my editing aliases or fetching files by hand

  Story: [040 Install a package by name](../requirements/stories/040-install-a-package-by-name.md)

  @ac-1
  Scenario: Install a Luau package and use its dependencies without editing aliases
    Given a file `.luaurc` containing:
      """
      { "aliases": { "local-code": "./local-code" } }
      """
    And a file `local-code/value.luau` containing:
      """
      return "local alias kept"
      """
    And a file `main.luau` containing:
      """
      local find = require("@FlipbookBatteries/src/find")
      local base64 = require("./Packages/Lute@v1.0.0/batteries/base64")
      print(type(find), buffer.tostring(base64.encode(buffer.fromstring("loom"))))
      print(require("@local-code/value"))
      """
    When I run neoc install FlipbookBatteries
    Then it exits with status 0
    When I run neoc run --no-prompt --allow @lute/fs,@lute/process,@lute/system main.luau
    Then it exits with status 0
    And stdout contains `bG9vbQ==`
    And stdout contains `local alias kept`
    Then the file `loom.config.luau` mentions `flipbook-labs/flipbook-batteries`
    When I run neoc build
    Then it exits with status 0
    When I run neoc install nonexistent-short-name
    Then it exits with status 1
    And stderr says `nonexistent-short-name`
    When I run neoc run --no-prompt --allow @lute/fs,@lute/process,@lute/system main.luau
    Then it exits with status 0
    And stdout contains `local alias kept`

  @ac-2 @unix
  Scenario: Install a native package by the same command and load it with a grant
    Given a file `main.luau` containing:
      """
      assert(require("@hyper") ~= nil)
      print("hyper loaded")
      """
    When I run neoc install hyper
    Then it exits with status 0
    When I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied`
    When I run neoc run --no-prompt --allow hyper main.luau
    Then it exits with status 0
    And stdout is `hyper loaded`
    When I run neoc build
    Then it exits with status 0

  @ac-2 @windows
  Scenario: A Windows project refuses native releases
    When I run neoc install hyper
    Then it exits with status 1
    And stderr says `native modules are not supported on Windows`
