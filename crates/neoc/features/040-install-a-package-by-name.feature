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

  @ac-1 @ac-2 @ac-035-7 @unix
  Scenario: Install a Luau greeting package that declares a separate native dependency
    Given the Luau greeting release depends on a native greetings library
    And a file `main.luau` containing:
      """
      print(require("@greeting")("world"))
      """
    When I run neoc install example/greeting@v1
    Then it exits with status 0
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 1
    And stderr says `permission denied`
    When I run neoc run --no-prompt --allow hello_native main.luau
    Then it exits with status 0
    And stdout is `hello, world`

  @ac-2 @windows
  Scenario: A Windows project refuses native releases
    When I run neoc install hyper
    Then it exits with status 1
    And stderr says `native modules are not supported on Windows`

  @ac-6
  Scenario: Install from a release mirror that rejects any GitHub credential
    Given the environment variable `GH_TOKEN` is `fixture-only`
    And the environment variable `GITHUB_TOKEN` is `fixture-fallback`
    And the paint release depends on pigment under the alias batteries
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` mentions `example/paint`

  @ac-1 @ac-3
  Scenario: Reuse a Loom dependency whose GitHub URL uses the Git clone spelling
    Given the paint release depends on pigment under the alias batteries
    And a file `loom.config.luau` containing:
      """
      return {package={name="app", version="0.1.0", dependencies={paint={sourceKind="github", source="https://github.com/Example/Paint.git/",rev="v1.2.3"}}}}
      """
    And a file `main.luau` containing:
      """
      print(require("@paint"))
      """
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` mentions `https://github.com/Example/Paint.git/`
    Given I record the file `loom.config.luau`
    And I record the file `.luaurc`
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `ultramarine`

  @ac-3 @windows
  Scenario: Undo a partial install when the last configuration file is read-only
    Given the paint release depends on pigment under the alias batteries
    And a file `loom.config.luau` containing:
      """
      return {package={name="app",version="0.1.0"}}
      """
    And a file `.luaurc` containing:
      """
      {"aliases":{"ours":"./value"}}
      """
    And a file `value.luau` containing:
      """
      return "still available"
      """
    And a file `main.luau` containing:
      """
      print(require("@ours"))
      """
    And I record the file `loom.config.luau`
    And I record the file `.luaurc`
    And the alias file is read-only
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `.luaurc`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    And the file `Packages` does not exist
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `still available`
    Given the alias file is writable
    When I run neoc install example/paint
    Then it exits with status 0

  @ac-3
  Scenario: A retry refuses to overwrite a local change to a shared dependency
    Given the paint release depends on pigment under the alias batteries
    And a file `main.luau` containing:
      """
      print(require("@paint"))
      """
    When I run neoc install example/paint
    Then it exits with status 0
    Given I record the file `loom.config.luau`
    And I record the file `.luaurc`
    And a file `Packages/pigment@one/init.luau` containing:
      """
      return "local paint"
      """
    When I run neoc install example/paint
    Then it exits with status 1
    And stderr says `Packages/pigment@one already exists with different contents`
    And the file `loom.config.luau` matches its recorded bytes
    And the file `.luaurc` matches its recorded bytes
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `local paint`

  @ac-3
  Scenario Outline: A failed lookup leaves the existing app usable
    Given the package host has incomplete releases
    And a file `main.luau` containing:
      """
      print("working")
      """
    When I run neoc install <package>
    Then it exits with status 1
    And stderr says `<diagnostic>`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    And the file `.luaurc` does not exist
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `working`

    Examples:
      | package           | diagnostic               |
      | team/tool         | 404                      |
      | team/tool@v1      | release names v2         |
      | team/tool@v3      | release tags/v3          |
      | team/tool@main    | expected a source zip    |
      | team/tool@binary  | publish a native release |

  @ac-1 @ac-3
  Scenario Outline: Seal and install with an existing JSON alias file starting with a comment
    Given the paint release depends on pigment under the alias batteries
    And a file `main.luau` containing:
      """
      print(require("@local-code") .. " " .. require("@paint"))
      """
    And a file `local-code.luau` containing:
      """
      return "original"
      """
    When I run neoc install example/paint
    Then it exits with status 0
    Given a file `.luaurc` containing:
      """
      <comment>
      { "aliases": { "local-code": "./local-code" } }
      """
    And I record the file `.luaurc`
    When I run neoc build
    Then it exits with status 0
    And the file `.luaurc` matches its recorded bytes
    When I run neoc install example/paint
    Then it exits with status 0
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `original ultramarine`

    Examples:
      | comment               |
      | // Project aliases    |
      | /* Project aliases */ |

  @ac-3 @ac-5
  Scenario: Keep computed aliases and run the installed dependency offline, including from its sealed archive
    Given the paint release depends on pigment under the alias batteries
    And a file `.config.luau` containing:
      """
      local name = "helper"
      return { luau = { aliases = { [name] = "./helper" } } }
      """
    And a file `helper.luau` containing:
      """
      return "old alias"
      """
    And a file `main.luau` containing:
      """
      print(require("@helper"))
      """
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `old alias`
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `.luaurc` does not exist
    Given I record the file `loom.config.luau`
    And a file `Packages/pigment@one/.gitignore` containing:
      """
      tmp/
      """
    When I run neoc install example/paint
    Then it exits with status 0
    And the file `loom.config.luau` matches its recorded bytes
    Given a file `main.luau` containing:
      """
      print(require("@helper") .. " " .. require("@paint"))
      """
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `old alias ultramarine`
    When I run neoc build
    Then it exits with status 0
    When I execute the sealed app from dist
    Then it exits with status 0
    And stdout is `old alias ultramarine`

  @ac-3
  Scenario: Refuse a release with the wrong checksum and keep my project working
    Given the colour native release has a wrong checksum
    And a file `.luaurc` containing:
      """
      {"aliases":{"ours":"./value"}}
      """
    And a file `neoc.json` containing:
      """
      {"allow":[]}
      """
    And I record the file `.luaurc`
    And I record the file `neoc.json`
    And a file `value.luau` containing:
      """
      return "unchanged"
      """
    And a file `main.luau` containing:
      """
      print(require("@ours"))
      """
    When I run neoc install example/colour@1.2.3 --target linux_x64
    Then it exits with status 1
    And stderr says `checksum does not match`
    And the file `Packages` does not exist
    And the file `loom.config.luau` does not exist
    And the file `.luaurc` matches its recorded bytes
    And the file `neoc.json` matches its recorded bytes
    When I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `unchanged`

  @ac-4
  Scenario: Install into a fresh app and keep the editor definitions at the scaffold's pinned paths
    When I run neoc init consumer --kind app
    Then it exits with status 0
    Given I am in the folder `consumer`
    And the tool release and the scaffold's pinned editor definitions are available
    And I record the file `consumer/.vscode/settings.json`
    When I run neoc install example/tool@v1
    Then it exits with status 0
    And the editor definitions are installed at the scaffold's aliases without unrelated repository files
    And the file `consumer/.vscode/settings.json` matches its recorded bytes
    Given a file `consumer/main.luau` containing:
      """
      print(require("@tool"))
      """
    When the package release host goes offline
    And I run neoc run --no-prompt main.luau
    Then it exits with status 0
    And stdout is `painted`
    When I run neoc build
    Then it exits with status 0

  @ac-5
  Scenario: Refuse a checksummed native library exporting another package's entry
    Given the colour native release is checksummed but exports luaopen_wrong
    When I run neoc install example/colour@v1.2.3 --target linux_x64
    Then it exits with status 1
    And stderr says `luaopen_colour`
    And the file `Packages` does not exist
